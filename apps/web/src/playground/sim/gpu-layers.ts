import type { DrawClip, DrawScroller, PhoenixFrame } from '~/playground/engine/preview';

export type Offset = [x: number, y: number];

export type Mask = Pick<DrawClip, 'frame' | 'radii'>;

export type Layer = { shift: Offset; clip: PhoenixFrame | null; mask: Mask | null };

const ROOT: Layer = { shift: [0, 0], clip: null, mask: null };

/**
 * The part two frames share.
 * @param clip The clipping frame, or null for no clipping.
 * @param frame The frame to clip.
 * @returns The shared part, empty when they do not meet.
 */
export function intersect(clip: PhoenixFrame | null, frame: PhoenixFrame): PhoenixFrame {
	if (!clip) {
		return frame;
	}

	const left = Math.max(clip[0], frame[0]);
	const top = Math.max(clip[1], frame[1]);
	const right = Math.min(clip[0] + clip[2], frame[0] + frame[2]);
	const bottom = Math.min(clip[1] + clip[3], frame[1] + frame[3]);

	return [left, top, Math.max(0, right - left), Math.max(0, bottom - top)];
}

/**
 * Moves a frame.
 * @param frame The frame.
 * @param shift How far to move it.
 * @returns The moved frame.
 */
export function shifted([x, y, width, height]: PhoenixFrame, shift: Offset): PhoenixFrame {
	return [x + shift[0], y + shift[1], width, height];
}

/**
 * Places each scroller's content on the screen: the screen itself comes first, then one layer per scroller.
 * @param scrollers The drawing's scrollers, each after the one holding it.
 * @param offsets How far each scroller is scrolled.
 * @param scale Device pixels per point; shifts land on whole pixels so text stays sharp.
 * @returns Where each layer's content moves and what clips it.
 */
export function placeLayers(scrollers: DrawScroller[], offsets: Offset[], scale: number): Layer[] {
	const layers: Layer[] = [ROOT];
	const snap = (value: number) => Math.round(value * scale) / scale;

	scrollers.forEach((scroller, index) => {
		const parent = layers[layerOf(scroller.parent)] ?? ROOT;
		const viewport = shifted(scroller.viewport, parent.shift);
		const [left, top] = offsets[index] ?? scroller.offset;
		const mask = scroller.clip && {
			frame: shifted(scroller.clip.frame, parent.shift),
			radii: scroller.clip.radii,
		};

		layers.push({
			shift: [snap(viewport[0] - left), snap(viewport[1] - top)],
			clip: intersect(parent.clip, mask ? intersect(mask.frame, viewport) : viewport),
			mask: mask ?? parent.mask,
		});
	});

	return layers;
}

/**
 * The layer holding a scroller's content.
 * @param scroller The scroller's index, or null for the screen itself.
 * @returns Its index in what placeLayers returns.
 */
export function layerOf(scroller: number | null): number {
	return scroller === null ? 0 : scroller + 1;
}
