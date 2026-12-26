import { nodeOf } from './phoenix-inspector';

const HOLDS_PLACE = '.phoenix-gpu-scroller';
const SCROLLERS = [HOLDS_PLACE, '.phoenix-list'];
const ROW = 'message-row';
const NEW_LINE = 'new-messages';
const AWAY_SHARE = 1 / 2;

/**
 * Where the chat is scrolled to: away from its newest message, below the first new one, and the first and last
 * message in view. A chat drawn without a GPU can't keep its place while rows come and go, so it names none.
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
	const elements = [
		...page.querySelectorAll(SCROLLERS.map((scroller) => `${scroller} *`).join()),
	];
	const row = elements.find((element) => nodeOf(element)?.props.accessibilityId === ROW);
	const chat = scrollerOf(row);

	if (!chat) {
		return undefined;
	}

	const line = elements.find((element) => nodeOf(element)?.props.key === NEW_LINE);
	const { top, bottom } = chat.getBoundingClientRect();
	const rows = chat.matches(HOLDS_PLACE) ? elements : [];
	const inView = rows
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
		pastNew: line !== undefined && line.getBoundingClientRect().bottom < top,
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
