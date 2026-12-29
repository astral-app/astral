import { nodeChanges, nodeOf } from './drawn-nodes';
import { rowsInView } from './rows-in-view';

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

type Row = { element: Element; key: string };

type Chat = {
	changes: number;
	scroller: Element | undefined;
	line: Element | undefined;
	rows: Row[];
};

const chats = new WeakMap<Element, Chat>();

function scrollerOf(row: Element): Element | null {
	return row.closest(SCROLLERS.join());
}

function rowOf(element: Element): Row[] {
	const key = nodeOf(element)?.props.key;

	return typeof key === 'string' ? [{ element, key }] : [];
}

function findChat(page: Element): Chat {
	const found = [...page.querySelectorAll(`[data-phoenix-id="${ROW}"]`)];
	const scroller = found.map(scrollerOf).find((holder) => holder !== null) ?? undefined;
	const line =
		scroller &&
		[...scroller.querySelectorAll('*')].find(
			(element) => nodeOf(element)?.props.key === NEW_LINE,
		);
	const rows = scroller?.matches(HOLDS_PLACE)
		? found.filter((element) => scroller.contains(element)).flatMap(rowOf)
		: [];

	return { changes: nodeChanges(), scroller, line, rows };
}

function isCurrent({ changes, scroller, line, rows }: Chat): boolean {
	return (
		changes === nodeChanges() &&
		scroller?.isConnected !== false &&
		line?.isConnected !== false &&
		rows.every(({ element }) => element.isConnected)
	);
}

function chatOn(page: Element): Chat {
	const known = chats.get(page);

	if (known && isCurrent(known)) {
		return known;
	}

	const chat = findChat(page);

	chats.set(page, chat);

	return chat;
}

/**
 * Finds out where the chat on a screen is scrolled to.
 * @param page The screen.
 * @returns The place, or undefined when the screen has no chat.
 */
export function chatPlace(page: Element): ChatPlace | undefined {
	const { scroller, line, rows } = chatOn(page);

	if (!scroller) {
		return undefined;
	}

	const view = scroller.getBoundingClientRect();
	const inView = rowsInView(
		rows.length,
		(index) => rows[index].element.getBoundingClientRect(),
		view,
	);
	const below = scroller.scrollHeight - scroller.clientHeight - scroller.scrollTop;

	return {
		away: below > scroller.clientHeight * AWAY_SHARE,
		pastNew: line !== undefined && line.getBoundingClientRect().bottom < view.top,
		top: inView && rows[inView[0]]?.key,
		bottom: inView && rows[inView[1]]?.key,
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
