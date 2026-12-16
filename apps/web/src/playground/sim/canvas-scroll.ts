import type { DrawScroller } from '~/playground/engine/preview';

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
