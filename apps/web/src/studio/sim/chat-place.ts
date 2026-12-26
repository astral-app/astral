import { nodeOf } from './phoenix-inspector';

const SCROLLERS = ['.phoenix-gpu-scroller', '.phoenix-list'];
const ROW = 'message-row';
const NEW_LINE = 'new-messages';
const AWAY_SHARE = 1 / 2;

/**
 * Where the chat is scrolled to: away from its newest message, below the first new one, and the first and last
 * message in view.
 */
export type ChatPlace = {
	away: boolean;
	pastNew: boolean;
	top: string | undefined;
	bottom: string | undefined;
};

function scrollerOf(row: Element | undefined): Element | null {
	return row?.closest(SCROLLERS.join()) ?? null;
}

/**
 * Finds out where the chat on a screen is scrolled to.
 * @param page The screen.
 * @returns The place, or undefined when the screen has no chat.
 */
export function chatPlace(page: Element): ChatPlace | undefined {
	const elements = [...page.querySelectorAll(SCROLLERS.map((scroller) => `${scroller} *`).join())];
	const row = elements.find((element) => nodeOf(element)?.props.accessibilityId === ROW);
	const chat = scrollerOf(row);

	if (!chat) {
		return undefined;
	}

	const line = elements.find((element) => nodeOf(element)?.props.key === NEW_LINE);
	const { top, bottom } = chat.getBoundingClientRect();
	const inView = elements
		.filter((element) => {
			const { accessibilityId, key } = nodeOf(element)?.props ?? {};
			const place = element.getBoundingClientRect();

			return (
				accessibilityId === ROW &&
				typeof key === 'string' &&
				place.bottom > top &&
				place.top < bottom
			);
		})
		.map((element) => String(nodeOf(element)?.props.key));
	const below = chat.scrollHeight - chat.clientHeight - chat.scrollTop;

	return {
		away: below > chat.clientHeight * AWAY_SHARE,
		pastNew:
			line !== undefined &&
			line.getBoundingClientRect().bottom < top,
		top: inView.at(0),
		bottom: inView.at(-1),
	};
}

/**
 * Whether two places are the same.
 * @param place One place.
 * @param other The other, if any.
 * @returns Whether nothing changed.
 */
export function isSamePlace(place: ChatPlace, other: ChatPlace | undefined): boolean {
	return (
		place.away === other?.away &&
		place.pastNew === other.pastNew &&
		place.top === other.top &&
		place.bottom === other.bottom
	);
}
