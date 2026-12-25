import { nodeOf } from './phoenix-inspector';

const SCROLLER = '.phoenix-gpu-scroller';
const ROW = 'message-row';
const NEW_LINE = 'new-messages';
const AWAY_SHARE = 1 / 2;

/** Where the chat is scrolled to: away from its newest message, and below the first new one. */
export type ChatPlace = { away: boolean; pastNew: boolean };

function scrollerOf(row: Element | undefined): Element | null {
	return row?.closest(SCROLLER) ?? null;
}

/**
 * Finds out where the chat on a screen is scrolled to.
 * @param page The screen.
 * @returns The place, or undefined when the screen has no chat.
 */
export function chatPlace(page: Element): ChatPlace | undefined {
	const elements = [...page.querySelectorAll(`${SCROLLER} *`)];
	const row = elements.find((element) => nodeOf(element)?.props.accessibilityId === ROW);
	const chat = scrollerOf(row);

	if (!chat) {
		return undefined;
	}

	const line = elements.find((element) => nodeOf(element)?.props.key === NEW_LINE);
	const below = chat.scrollHeight - chat.clientHeight - chat.scrollTop;

	return {
		away: below > chat.clientHeight * AWAY_SHARE,
		pastNew:
			line !== undefined &&
			line.getBoundingClientRect().bottom < chat.getBoundingClientRect().top,
	};
}

/**
 * Whether two places are the same.
 * @param place One place.
 * @param other The other, if any.
 * @returns Whether nothing changed.
 */
export function isSamePlace(place: ChatPlace, other: ChatPlace | undefined): boolean {
	return place.away === other?.away && place.pastNew === other.pastNew;
}
