import type { ScreenNode } from '~/playground/engine/phone';

import { nodeOf } from './phoenix-inspector';

const SCROLLER = '.phoenix-gpu-scroller';

function firstId(scroller: Element): number | undefined {
	for (const element of scroller.querySelectorAll('*')) {
		const node = nodeOf(element) as ScreenNode | undefined;

		if (node) {
			return node.id;
		}
	}

	return undefined;
}

/**
 * Scrolls a screen's lists to where the screen it covers has them, so what shows around a sheet stays put.
 * @param from The covered screen.
 * @param to The screen drawn over it.
 */
export function carryScroll(from: HTMLElement, to: HTMLElement) {
	const offsets = new Map(
		[...from.querySelectorAll(SCROLLER)].map((scroller) => [firstId(scroller), scroller]),
	);

	for (const scroller of to.querySelectorAll(SCROLLER)) {
		const id = firstId(scroller);
		const covered = id === undefined ? undefined : offsets.get(id);

		if (covered) {
			scroller.scrollTop = covered.scrollTop;
			scroller.scrollLeft = covered.scrollLeft;
		}
	}
}

/**
 * Scrolls a screen's lists to their end, as a chat does after sending.
 * @param page The screen.
 */
export function scrollToEnd(page: HTMLElement) {
	for (const scroller of page.querySelectorAll(SCROLLER)) {
		scroller.scrollTop = scroller.scrollHeight;
	}
}
