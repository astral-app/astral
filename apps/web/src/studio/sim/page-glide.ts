import { cancelFrame, requestFrame } from './phone-window';

const DURATION_MS = 300;

/**
 * How far along an animated page turn is, starting and ending gently like UIKit's.
 * @param elapsed Milliseconds since it started.
 * @returns The share of the way, from 0 to 1.
 */
export function progress(elapsed: number): number {
	const share = Math.max(0, Math.min(1, elapsed / DURATION_MS));

	return share * share * (3 - 2 * share);
}

/**
 * Turns pagers to the page they are told to show.
 * @returns What starts a turn, tells which pagers are turning, and stops everything.
 */
export function createPageGlide() {
	const turning = new Map<Element, number>();

	function stop(element: Element) {
		cancelFrame(turning.get(element) ?? 0);
		turning.delete(element);
	}

	function turn(element: Element, left: number) {
		stop(element);

		const from = element.scrollLeft;
		const started = performance.now();

		function step(now: number) {
			const share = progress(now - started);

			element.scrollLeft = from + (left - from) * share;

			if (share < 1 && element.isConnected) {
				turning.set(element, requestFrame(step));
			} else {
				turning.delete(element);
			}
		}

		turning.set(element, requestFrame(step));
	}

	return {
		turn,
		isTurning: (element: Element) => turning.has(element),
		stop: () => [...turning.keys()].forEach(stop),
	};
}
