import type { DrawLabel, DrawRun, PhoenixFrame } from '~/studio/engine/preview';

import {
	labelFont,
	lineHeightOf,
	lineStart,
	runFont,
	wrapRuns,
	type PlacedPiece,
} from './label-runs';
import { screenDirection } from './direction';

const PAGE_SIZE = 2048;
const MAX_PAGES = 6;
const PADDING = 1;
const EMOJI_FONT = "'Apple Color Emoji', 'Segoe UI Emoji', 'Noto Color Emoji', sans-serif";
const PLAIN_RADIUS = 3;
const TEXT_HEIGHT = 1.26;
const STROKE_PART = 16;
const UNDERLINE_DROP = 0.12;
const STRIKE_RISE = 0.28;

export type PlacedLabel = {
	group: GPUBindGroup;
	uv: PhoenixFrame;
	size: [width: number, height: number];
	images: LabelImage[];
};

export type LabelImage = { uri: string; tint: number[] | null; frame: PhoenixFrame };

type Page = {
	canvas: OffscreenCanvas;
	context: OffscreenCanvasRenderingContext2D;
	texture: GPUTexture;
	group: GPUBindGroup;
	x: number;
	y: number;
	row: number;
	dirty: [top: number, bottom: number] | null;
};

export type LabelAtlas = {
	place: (label: DrawLabel, frame: PhoenixFrame, scale: number) => PlacedLabel | undefined;
	upload: () => void;
	trim: () => void;
	clear: () => void;
};

function cssColor(color: number[]): string {
	const [red = 0, green = 0, blue = 0, alpha = 1] = color;

	return `rgba(${Math.round(red * 255)}, ${Math.round(green * 255)}, ${Math.round(blue * 255)}, ${alpha})`;
}

function joins(run: DrawRun, next: DrawRun | undefined): boolean {
	return Boolean(run.chip && next?.chip && run.background?.join() === next.background?.join());
}

function drawChips(
	context: OffscreenCanvasRenderingContext2D,
	label: DrawLabel,
	pieces: PlacedPiece[],
	left: number,
	middle: number,
) {
	let first = 0;

	while (first < pieces.length) {
		const { run, x } = pieces[first]!;
		let last = first;

		while (joins(run, pieces[last + 1]?.run)) {
			last += 1;
		}

		const end = pieces[last]!;

		if (run.background) {
			const fitted = label.size * run.scale * TEXT_HEIGHT;
			const height = run.chip ? (run.chip.height ?? fitted) : lineHeightOf(label);

			context.fillStyle = cssColor(run.background);
			context.beginPath();
			context.roundRect(
				left + x,
				middle - height / 2,
				end.x + end.width - x,
				height,
				run.chip?.radius ?? PLAIN_RADIUS,
			);
			context.fill();
		}

		first = last + 1;
	}
}

function drawStroke(
	context: OffscreenCanvasRenderingContext2D,
	piece: PlacedPiece,
	left: number,
	y: number,
	size: number,
) {
	context.fillRect(left + piece.x, y, piece.width, Math.max(1, size / STROKE_PART));
}

function riseOf(context: OffscreenCanvasRenderingContext2D): number {
	const { fontBoundingBoxAscent: ascent, fontBoundingBoxDescent: descent } =
		context.measureText('');

	return (ascent - descent) / 2;
}

function drawEmoji(
	context: OffscreenCanvasRenderingContext2D,
	text: string,
	center: number,
	middle: number,
	size: number,
) {
	context.font = `${size}px ${EMOJI_FONT}`;

	const drawn = context.measureText(text);
	const fitted = (size * size) / Math.max(drawn.width, 1);

	context.font = `${fitted}px ${EMOJI_FONT}`;

	const {
		width,
		actualBoundingBoxAscent: ascent,
		actualBoundingBoxDescent: descent,
	} = context.measureText(text);

	context.fillText(text, center - width / 2, middle + (ascent - descent) / 2);
}

function drawLabel(
	context: OffscreenCanvasRenderingContext2D,
	label: DrawLabel,
	width: number,
	height: number,
): LabelImage[] {
	const images: LabelImage[] = [];
	const measure = (text: string, run: DrawRun) => {
		context.font = runFont(label, run);

		return context.measureText(text).width;
	};
	let top = 0;

	context.beginPath();
	context.rect(0, 0, width, height);
	context.clip();
	context.textBaseline = 'alphabetic';

	context.font = labelFont(label);

	const rise = riseOf(context);

	for (const line of wrapRuns(label, width, measure)) {
		const left = lineStart(label, line, width);
		const middle = top + line.height / 2;

		drawChips(context, label, line.pieces, left, middle);

		for (const piece of line.pieces) {
			const { emoji, image, color, scale, underline, strike } = piece.run;

			if (image) {
				const side = emoji?.size ?? piece.width;

				images.push({
					uri: image.uri,
					tint: image.tint,
					frame: [
						left + piece.x + (piece.width - side) / 2,
						middle - side / 2,
						side,
						side,
					],
				});
				continue;
			}

			if (emoji) {
				drawEmoji(
					context,
					piece.text,
					left + piece.x + piece.width / 2,
					middle,
					emoji.size,
				);
				continue;
			}

			context.font = runFont(label, piece.run);
			context.fillStyle = cssColor(color ?? label.color);

			const baseline = middle + (piece.run.chip ? riseOf(context) : rise);
			const size = label.size * scale;

			context.fillText(piece.text, left + piece.x, baseline);

			if (underline) {
				drawStroke(context, piece, left, baseline + size * UNDERLINE_DROP, size);
			}

			if (strike) {
				drawStroke(context, piece, left, baseline - size * STRIKE_RISE, size);
			}
		}

		top += line.height;
	}

	return images;
}

/**
 * Keeps drawn labels in a few large textures, so a label is wrapped and drawn once however often it is painted.
 * @param device The GPU device.
 * @param groupOf Binds a texture for the picture shader.
 * @returns The atlas.
 */
export function createLabelAtlas(
	device: GPUDevice,
	groupOf: (texture: GPUTexture) => GPUBindGroup,
): LabelAtlas {
	let pages: Page[] = [];
	let placed = new Map<string, PlacedLabel>();

	function addPage(width: number, height: number): Page | undefined {
		const limit = device.limits.maxTextureDimension2D;
		const size: [number, number] = [
			Math.min(limit, Math.max(PAGE_SIZE, width)),
			Math.min(limit, Math.max(PAGE_SIZE, height)),
		];
		const canvas = new OffscreenCanvas(...size);
		const context = canvas.getContext('2d');

		if (!context) {
			return undefined;
		}

		const texture = device.createTexture({
			size,
			format: 'rgba8unorm',
			usage:
				GPUTextureUsage.TEXTURE_BINDING |
				GPUTextureUsage.COPY_DST |
				GPUTextureUsage.RENDER_ATTACHMENT,
		});
		const page: Page = {
			canvas,
			context,
			texture,
			group: groupOf(texture),
			x: 0,
			y: 0,
			row: 0,
			dirty: null,
		};
		pages.push(page);

		return page;
	}

	function fits(page: Page, width: number, height: number): boolean {
		if (page.x + width > page.canvas.width) {
			page.x = 0;
			page.y += page.row;
			page.row = 0;
		}

		return page.y + height <= page.canvas.height;
	}

	function place(
		label: DrawLabel,
		[, , width, height]: PhoenixFrame,
		scale: number,
	): PlacedLabel | undefined {
		const key = JSON.stringify([label, width, height, scale, screenDirection()]);
		const known = placed.get(key);

		if (known) {
			return known;
		}

		const pixelWidth = Math.ceil(width * scale);
		const pixelHeight = Math.ceil(height * scale);

		if (pixelWidth <= 0 || pixelHeight <= 0) {
			return undefined;
		}

		const slotWidth = pixelWidth + PADDING;
		const slotHeight = pixelHeight + PADDING;
		const last = pages.at(-1);
		const page =
			last && fits(last, slotWidth, slotHeight) ? last : addPage(slotWidth, slotHeight);

		if (!page) {
			return undefined;
		}

		const { context, canvas, x, y } = page;
		context.save();
		context.setTransform(scale, 0, 0, scale, x, y);
		const images = drawLabel(context, label, width, height);
		context.restore();

		page.x += slotWidth;
		page.row = Math.max(page.row, slotHeight);
		page.dirty = [
			Math.min(page.dirty?.[0] ?? y, y),
			Math.max(page.dirty?.[1] ?? 0, y + slotHeight),
		];

		const entry: PlacedLabel = {
			group: page.group,
			uv: [
				x / canvas.width,
				y / canvas.height,
				pixelWidth / canvas.width,
				pixelHeight / canvas.height,
			],
			size: [pixelWidth / scale, pixelHeight / scale],
			images,
		};
		placed.set(key, entry);

		return entry;
	}

	function upload() {
		for (const page of pages) {
			if (!page.dirty) {
				continue;
			}

			const [top, end] = page.dirty;
			const bottom = Math.min(end, page.canvas.height);
			page.dirty = null;
			device.queue.copyExternalImageToTexture(
				{ source: page.canvas, origin: [0, top] },
				{ texture: page.texture, origin: [0, top], premultipliedAlpha: true },
				[page.canvas.width, bottom - top],
			);
		}
	}

	function clear() {
		pages = [];
		placed = new Map();
	}

	function trim() {
		if (pages.length > MAX_PAGES) {
			clear();
		}
	}

	return { place, upload, trim, clear };
}
