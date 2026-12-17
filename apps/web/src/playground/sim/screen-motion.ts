import { PAGE_IN, PAGE_OUT, type Timing } from './motion-curves';

/** How a screen enters: sliding in from the right, or as a sheet from below. */
export type Motion = 'push' | 'sheet';

const FADE: Timing = { ...PAGE_IN, duration: 200 };

const AWAY: Record<Motion, Keyframe> = {
	push: { transform: 'translateX(100%)' },
	sheet: { opacity: 0 },
};
const HERE: Record<Motion, Keyframe> = {
	push: { transform: 'translateX(0)' },
	sheet: { opacity: 1 },
};

function play(element: HTMLElement, frames: Keyframe[], timing: Timing): Promise<void> {
	const animation = element.animate(frames, { ...timing, fill: 'both' });

	return animation.finished.then(
		() => undefined,
		() => undefined,
	);
}

/**
 * Puts a screen where it enters from, so it can be drawn before it is seen.
 * @param element The screen.
 * @param motion How it enters.
 */
export function placeAway(element: HTMLElement, motion: Motion) {
	Object.assign(element.style, AWAY[motion]);
}

/**
 * Puts a dragged screen at a distance from its place.
 * @param element The screen.
 * @param distance The distance in points.
 */
export function drag(element: HTMLElement, distance: number) {
	element.style.transform = distance ? `translateX(${distance}px)` : '';
}

/**
 * Stops a screen's motion and leaves it in its place.
 * @param element The screen.
 */
export function settle(element: HTMLElement) {
	for (const animation of element.getAnimations()) {
		animation.cancel();
	}

	element.style.transform = '';
	element.style.opacity = '';
}

/**
 * Moves a screen in over the one below it.
 * @param element The screen, placed away.
 * @param motion How it enters.
 * @returns A promise that resolves when it has arrived or was stopped.
 */
export function enter(element: HTMLElement, motion: Motion): Promise<void> {
	return play(element, [AWAY[motion], HERE[motion]], motion === 'sheet' ? FADE : PAGE_IN);
}

/**
 * Moves a screen off the one below it, from wherever a finger left it.
 * @param element The screen.
 * @param motion How it entered.
 * @param from How far it has been dragged, in points.
 * @returns A promise that resolves when it has left or was stopped.
 */
export function leave(element: HTMLElement, motion: Motion, from = 0): Promise<void> {
	const start = from ? { transform: `translateX(${from}px)` } : HERE[motion];

	return play(element, [start, AWAY[motion]], motion === 'sheet' ? FADE : PAGE_OUT);
}

/**
 * Moves a dragged screen back to its place.
 * @param element The screen.
 * @param from How far it has been dragged, in points.
 * @returns A promise that resolves when it is back or was stopped.
 */
export function comeBack(element: HTMLElement, from: number): Promise<void> {
	return play(element, [{ transform: `translateX(${from}px)` }, HERE.push], PAGE_IN);
}
