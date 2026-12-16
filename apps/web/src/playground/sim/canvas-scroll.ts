import type { DrawScroller, DrawScrolls } from '~/playground/engine/preview';

function contains(
	[x, y, width, height]: DrawScroller['viewport'],
	pointX: number,
	pointY: number,
): boolean {
	return pointX >= x && pointX < x + width && pointY >= y && pointY < y + height;
}

function moves(scroller: DrawScroller, deltaX: number, deltaY: number): boolean {
	const [offsetX, offsetY] = scroller.offset;
	const [maxX, maxY] = scroller.max;

	return (
		(deltaX < 0 && offsetX > 0) ||
		(deltaX > 0 && offsetX < maxX) ||
		(deltaY < 0 && offsetY > 0) ||
		(deltaY > 0 && offsetY < maxY)
	);
}

/**
 * Finds the innermost scroller under a point that can still move the way it is pushed.
 * @param scrollers The drawing's scrollers, outermost first.
 * @param x The point's x on the screen.
 * @param y The point's y on the screen.
 * @param deltaX The horizontal push.
 * @param deltaY The vertical push.
 * @returns The scroller, or undefined when none can move.
 */
export function scrollerAt(
	scrollers: DrawScroller[],
	x: number,
	y: number,
	deltaX: number,
	deltaY: number,
): DrawScroller | undefined {
	return scrollers.findLast(
		(scroller) => contains(scroller.viewport, x, y) && moves(scroller, deltaX, deltaY),
	);
}

/**
 * Moves one scroller by a delta, kept inside its range.
 * @param scrolls The current offsets.
 * @param scroller The scroller to move.
 * @param deltaX The horizontal move.
 * @param deltaY The vertical move.
 * @returns The offsets with that scroller moved.
 */
export function scrolledBy(
	scrolls: DrawScrolls,
	scroller: DrawScroller,
	deltaX: number,
	deltaY: number,
): DrawScrolls {
	const [offsetX, offsetY] = scroller.offset;
	const [maxX, maxY] = scroller.max;
	const clamp = (value: number, max: number) => Math.min(max, Math.max(0, value));

	return {
		...scrolls,
		[scroller.path]: [clamp(offsetX + deltaX, maxX), clamp(offsetY + deltaY, maxY)],
	};
}
