import type { ScreenNode } from '~/studio/engine/phone';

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

const HIGHLIGHT = 'rgba(88, 101, 242, 0.16)';
const HIGHLIGHT_MS = 2000;

/**
 * Scrolls a message to the middle of its list and tints it for a moment, as Discord does when jumping to it.
 * @param row The message's row.
 * @param atTop Whether to put the row at the top at once instead, as the expression picker does.
 * @param behavior How the list gets there: at once when the rows in between were not there before.
 */
export function revealRow(row: HTMLElement, atTop = false, behavior: ScrollBehavior = 'smooth') {
	if (atTop) {
		row.scrollIntoView({ block: 'start' });

		return;
	}

	row.scrollIntoView({ behavior, block: 'center' });
	row.animate([{ backgroundColor: HIGHLIGHT }, { backgroundColor: HIGHLIGHT, offset: 0.6 }, {}], {
		duration: HIGHLIGHT_MS,
		easing: 'ease-out',
	});
}
