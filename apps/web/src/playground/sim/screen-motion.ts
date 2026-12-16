import type { Motion } from './navigation';

const CURVE = 'cubic-bezier(0.2, 0.9, 0.25, 1)';
const DURATION_MS = 380;
const FADE_MS = 200;
const MIN_SLIDE_MS = 120;

const AWAY: Record<Motion, Keyframe> = {
	push: { transform: 'translateX(100%)' },
	cover: { transform: 'translateY(100%)' },
	sheet: { opacity: 0 },
};
const HERE: Record<Motion, Keyframe> = {
	push: { transform: 'translateX(0)' },
	cover: { transform: 'translateY(0)' },
	sheet: { opacity: 1 },
};

function play(element: HTMLElement, frames: Keyframe[], duration: number): Promise<void> {
	const animation = element.animate(frames, { duration, easing: CURVE, fill: 'both' });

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
	return play(element, [AWAY[motion], HERE[motion]], motion === 'sheet' ? FADE_MS : DURATION_MS);
}

/**
 * Moves a screen off the one below it, from wherever a finger left it.
 * @param element The screen.
 * @param motion How it entered.
 * @param from How far it has been dragged, in points.
 * @param width The screen's width in points.
 * @returns A promise that resolves when it has left or was stopped.
 */
export function leave(
	element: HTMLElement,
	motion: Motion,
	from = 0,
	width = element.offsetWidth,
): Promise<void> {
	const start = from ? { transform: `translateX(${from}px)` } : HERE[motion];
	const duration = motion === 'sheet' ? FADE_MS : DURATION_MS * (1 - from / width);

	return play(element, [start, AWAY[motion]], Math.max(MIN_SLIDE_MS, duration));
}

/**
 * Moves a dragged screen back to its place.
 * @param element The screen.
 * @param from How far it has been dragged, in points.
 * @param width The screen's width in points.
 * @returns A promise that resolves when it is back or was stopped.
 */
export function comeBack(element: HTMLElement, from: number, width: number): Promise<void> {
	return play(
		element,
		[{ transform: `translateX(${from}px)` }, HERE.push],
		Math.max(MIN_SLIDE_MS, (DURATION_MS * from) / width),
	);
}
