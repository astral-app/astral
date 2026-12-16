import type { DrawLabel, DrawRun, PhoenixFrame } from '~/playground/engine/preview';

import { LABEL_FONT, lineHeightOf, lineStart, runFont, wrapRuns } from './label-runs';

const PAGE_SIZE = 2048;
const MAX_PAGES = 6;
const PADDING = 1;

export type PlacedLabel = {
	group: GPUBindGroup;
	uv: PhoenixFrame;
	size: [width: number, height: number];
	images: LabelImage[];
};

export type LabelImage = { uri: string; frame: PhoenixFrame };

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

function drawLabel(
	context: OffscreenCanvasRenderingContext2D,
	label: DrawLabel,
	width: number,
	height: number,
): LabelImage[] {
	const images: LabelImage[] = [];
	const lineHeight = lineHeightOf(label);
	const measure = (text: string, run: DrawRun) => {
		context.font = runFont(label, run);

		return context.measureText(text).width;
	};

	context.beginPath();
	context.rect(0, 0, width, height);
	context.clip();
	context.textBaseline = 'alphabetic';
	context.font = `${label.weight} ${label.size}px ${LABEL_FONT}`;

	const { fontBoundingBoxAscent: ascent, fontBoundingBoxDescent: descent } =
		context.measureText('');
	const baseline = (lineHeight - ascent - descent) / 2 + ascent;

	wrapRuns(label, width, measure).forEach((line, index) => {
		const top = index * lineHeight;
		const left = lineStart(label, line, width);

		for (const piece of line.pieces) {
			if (piece.run.image) {
				const side = piece.width;
				const frame: PhoenixFrame = [
					left + piece.x,
					top + (lineHeight - side) / 2,
					side,
					side,
				];

				images.push({ uri: piece.run.image, frame });
				continue;
			}

			if (piece.run.background) {
				context.fillStyle = cssColor(piece.run.background);
				context.fillRect(left + piece.x, top, piece.width, lineHeight);
			}

			context.font = runFont(label, piece.run);
			context.fillStyle = cssColor(piece.run.color ?? label.color);
			context.fillText(piece.text, left + piece.x, top + baseline);
		}
	});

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
		const key = JSON.stringify([label, width, height, scale]);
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
