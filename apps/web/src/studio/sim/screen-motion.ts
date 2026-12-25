import type { Motion } from '~/studio/engine/rust/phone-routes.gen';

import {
	PAGE_IN,
	PAGE_OUT,
	STEP_FADE_IN,
	STEP_FADE_OUT,
	STEP_SHARE,
	STEP_SLIDE,
	type Timing,
} from './motion-curves';

/** How a screen enters: sliding in from the right, as a sheet from below, as Android pages step in, or growing out of a picture. */
export type { Motion };

const FADE: Timing = { ...PAGE_IN, duration: 200 };

const AWAY: Record<Motion, Keyframe> = {
	push: { transform: 'translateX(100%)' },
	sheet: { opacity: 0 },
	step: { opacity: 0 },
	grow: { opacity: 0 },
};
const HERE: Record<Motion, Keyframe> = {
	push: { transform: 'translateX(0)' },
	sheet: { opacity: 1 },
	step: { opacity: 1 },
	grow: { opacity: 1 },
};

function play(element: HTMLElement, frames: Keyframe[], timing: Timing): Promise<void> {
	const animation = element.animate(frames, { ...timing, fill: 'both' });

	return animation.finished.then(
		() => undefined,
		() => undefined,
	);
}

const STEP_ASIDE = `translateX(${STEP_SHARE * 100}%)`;
const STEP_BACK = `translateX(${-STEP_SHARE * 100}%)`;

async function step(element: HTMLElement, below: HTMLElement | undefined, enters: boolean) {
	const there: Keyframe = { transform: STEP_ASIDE };
	const beneath: Keyframe = { transform: STEP_BACK };
	const here: Keyframe = { transform: HERE.push.transform };
	const order = (from: Keyframe, to: Keyframe) => (enters ? [from, to] : [to, from]);

	await Promise.all([
		play(element, order(there, here), STEP_SLIDE),
		play(element, order(AWAY.step, HERE.step), enters ? STEP_FADE_IN : STEP_FADE_OUT),
		below && play(below, order(here, beneath), STEP_SLIDE),
	]);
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
 * @param below The screen below it.
 * @returns A promise that resolves when it has arrived or was stopped.
 */
export function enter(element: HTMLElement, motion: Motion, below?: HTMLElement): Promise<void> {
	if (motion === 'step') {
		return step(element, below, true);
	}

	return play(element, [AWAY[motion], HERE[motion]], motion === 'push' ? PAGE_IN : FADE);
}

/**
 * Moves a screen off the one below it, from wherever a finger left it.
 * @param element The screen.
 * @param motion How it entered.
 * @param from How far it has been dragged, in points.
 * @param below The screen below it.
 * @returns A promise that resolves when it has left or was stopped.
 */
export function leave(
	element: HTMLElement,
	motion: Motion,
	from = 0,
	below?: HTMLElement,
): Promise<void> {
	if (motion === 'step') {
		return step(element, below, false);
	}

	const start = from ? { transform: `translateX(${from}px)` } : HERE[motion];

	return play(element, [start, AWAY[motion]], motion === 'push' ? PAGE_OUT : FADE);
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
