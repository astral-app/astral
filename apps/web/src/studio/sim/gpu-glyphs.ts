import type { DrawLabel, DrawRun, PhoenixFrame } from '~/studio/engine/preview';
import { engine } from '~/studio/engine/engine';

import { lineStart, packFamily } from './label-runs';
import { screenDirection } from './direction';
import { wrapRuns } from './text-layout';

const PAGE_SIZE = 2048;
const GAP = 1;
const CHANNELS = 4;
const SHAPED_LIMIT = 8000;

type ShapedGlyph = { glyph: number; x: number; y: number };

type ShapedPiece = { face: string; glyphs: ShapedGlyph[]; ascent: number; descent: number };

type GlyphField = {
	width: number;
	height: number;
	left: number;
	top: number;
	em: number;
	field: number[];
};

type Slot = {
	uv: PhoenixFrame;
	left: number;
	top: number;
	width: number;
	height: number;
	em: number;
};

const EMPTY: Slot = { uv: [0, 0, 0, 0], left: 0, top: 0, width: 0, height: 0, em: 1 };

export type PlacedGlyph = { frame: PhoenixFrame; uv: PhoenixFrame; color: number[] };

export type GlyphAtlas = {
	group: GPUBindGroup;
	layout: (label: DrawLabel, frame: PhoenixFrame) => PlacedGlyph[] | undefined;
	trim: () => void;
	clear: () => void;
};

function isPlain(run: DrawRun): boolean {
	return (
		!run.emoji &&
		!run.image &&
		!run.chip &&
		!run.background &&
		!run.underline &&
		!run.strike &&
		!run.monospace &&
		run.advance === null
	);
}

function expanded(field: number[]): Uint8Array<ArrayBuffer> {
	const pixels = new Uint8Array(field.length * CHANNELS);

	field.forEach((value, index) => pixels.fill(value, index * CHANNELS, (index + 1) * CHANNELS));

	return pixels;
}

/**
 * Keeps signed distance fields of gg sans glyphs, drawn once in Rust at one size, so text stays sharp at any zoom and
 * every size reuses the same glyphs.
 * @param device The GPU device.
 * @param groupOf Binds a texture for the picture shader.
 * @returns The atlas.
 */
export function createGlyphAtlas(
	device: GPUDevice,
	groupOf: (texture: GPUTexture) => GPUBindGroup,
): GlyphAtlas {
	const texture = device.createTexture({
		size: [PAGE_SIZE, PAGE_SIZE],
		format: 'rgba8unorm',
		usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST,
	});
	const group = groupOf(texture);
	let slots = new Map<string, Slot>();
	let shaped = new Map<string, ShapedPiece | null>();
	let x = 0;
	let y = 0;
	let row = 0;
	let full = false;

	function clear() {
		slots = new Map();
		shaped = new Map();
		x = 0;
		y = 0;
		row = 0;
		full = false;
	}

	function trim() {
		if (full) {
			clear();
		}
	}

	function shape(text: string, weight: number, italic: boolean, size: number) {
		const key = JSON.stringify([text, weight, italic, size]);

		if (!shaped.has(key)) {
			if (shaped.size > SHAPED_LIMIT) {
				shaped = new Map();
			}

			shaped.set(
				key,
				engine.tool<ShapedPiece | null>(
					'text_glyphs',
					JSON.stringify({ text, weight, italic, size }),
				),
			);
		}

		return shaped.get(key) ?? undefined;
	}

	function store(field: GlyphField): Slot | undefined {
		if (x + field.width + GAP > PAGE_SIZE) {
			x = 0;
			y += row;
			row = 0;
		}

		if (y + field.height + GAP > PAGE_SIZE) {
			full = true;

			return undefined;
		}

		if (field.width > 0 && field.height > 0) {
			device.queue.writeTexture(
				{ texture, origin: [x, y] },
				expanded(field.field),
				{ bytesPerRow: field.width * CHANNELS },
				[field.width, field.height],
			);
		}

		const slot: Slot = {
			uv: [x / PAGE_SIZE, y / PAGE_SIZE, field.width / PAGE_SIZE, field.height / PAGE_SIZE],
			left: field.left,
			top: field.top,
			width: field.width,
			height: field.height,
			em: field.em,
		};

		x += field.width + GAP;
		row = Math.max(row, field.height + GAP);

		return slot;
	}

	function slotOf(face: string, weight: number, italic: boolean, glyph: number) {
		const key = `${face}:${glyph}`;

		if (!slots.has(key)) {
			const field = engine.tool<GlyphField | null>(
				'glyph_field',
				JSON.stringify({ weight, italic, glyph }),
			);

			const slot = field ? store(field) : EMPTY;

			if (slot === undefined) {
				return undefined;
			}

			slots.set(key, slot);
		}

		return slots.get(key);
	}

	function layout(label: DrawLabel, [left, top, width]: PhoenixFrame): PlacedGlyph[] | undefined {
		if (packFamily() || screenDirection() === 'rtl' || !label.runs.every(isPlain)) {
			return undefined;
		}

		const base = shape('', label.weight, false, label.size);

		if (!base) {
			return undefined;
		}

		const rise = (base.ascent - base.descent) / 2;
		const placed: PlacedGlyph[] = [];
		let lineTop = 0;

		for (const line of wrapRuns(label, width)) {
			const start = left + lineStart(label, line, width);
			const baseline = top + lineTop + line.height / 2 + rise;

			for (const piece of line.pieces) {
				const { run } = piece;
				const weight = run.weight ?? label.weight;
				const size = label.size * run.scale;
				const glyphs = shape(piece.text, weight, run.italic, size);

				if (!glyphs) {
					return undefined;
				}

				for (const { glyph, x: across, y: down } of glyphs.glyphs) {
					const slot = slotOf(glyphs.face, weight, run.italic, glyph);

					if (slot === undefined) {
						return undefined;
					}

					if (slot.width === 0) {
						continue;
					}

					const ratio = size / slot.em;

					placed.push({
						frame: [
							start + piece.x + across + slot.left * ratio,
							baseline + down - slot.top * ratio,
							slot.width * ratio,
							slot.height * ratio,
						],
						uv: slot.uv,
						color: run.color ?? label.color,
					});
				}
			}

			lineTop += line.height;
		}

		return placed;
	}

	return { group, layout, trim, clear };
}
