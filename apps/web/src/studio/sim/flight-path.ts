import type { Box } from './photograph';

const FADE_LENGTH = 400;
const SMALLEST = 0.6;

/**
 * How a picture lies over a box it fills, cropping what does not fit.
 * @param box The box.
 * @param aspect The picture's width over its height.
 * @returns The picture's place inside the box.
 */
export function covering(box: Pick<Box, 'width' | 'height'>, aspect: number): Box {
	const width = Math.max(box.width, box.height * aspect);
	const height = width / aspect;

	return { left: (box.width - width) / 2, top: (box.height - height) / 2, width, height };
}

/**
 * A place on the way between two boxes.
 * @param from The box it starts in.
 * @param to The box it ends in.
 * @param share How much of the way is done.
 * @returns The box there.
 */
export function between(from: Box, to: Box, share: number): Box {
	const at = (start: number, end: number) => start + (end - start) * share;

	return {
		left: at(from.left, to.left),
		top: at(from.top, to.top),
		width: at(from.width, to.width),
		height: at(from.height, to.height),
	};
}

/**
 * Where a picture dragged down is, and how much of the dark behind it is left.
 * @param box Where it rests.
 * @param distance How far it was dragged, in points.
 * @returns The place and the share of the dark.
 */
export function dragged(box: Box, distance: number): { box: Box; dim: number } {
	const dim = Math.max(0, 1 - distance / FADE_LENGTH);
	const scale = SMALLEST + (1 - SMALLEST) * dim;
	const width = box.width * scale;
	const height = box.height * scale;

	return {
		box: {
			left: box.left + (box.width - width) / 2,
			top: box.top + (box.height - height) / 2 + distance,
			width,
			height,
		},
		dim,
	};
}
