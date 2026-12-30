import { expect, test } from 'bun:test';

import type { PhoenixNode } from '~/studio/engine/preview';
import { rememberNode } from '~/studio/sim/drawn-nodes';
import { chatPlace } from '~/studio/sim/chat-place';

const HEIGHT = 40;
const VIEW = 200;

type Piece = Element & { isConnected: boolean };

function keyed(key: string): PhoenixNode {
	return { kind: 'view', props: { key }, children: [] };
}

function screen(keys: string[]) {
	const counts = { searches: 0, measured: 0 };
	const pieces: Piece[] = [];
	const scroller = {
		isConnected: true,
		scrollTop: 0,
		clientHeight: VIEW,
		get scrollHeight() {
			return pieces.length * HEIGHT;
		},
		matches: () => true,
		contains: (piece: Piece) => pieces.includes(piece),
		querySelectorAll: () => pieces,
		getBoundingClientRect: () => ({ top: 0, bottom: VIEW }),
	};

	function add(key: string) {
		const drawn: object = {
			isConnected: true,
			closest: () => scroller,
			getBoundingClientRect: () => {
				counts.measured += 1;

				const top = pieces.indexOf(drawn as Piece) * HEIGHT - scroller.scrollTop;

				return { top, bottom: top + HEIGHT };
			},
		};
		const piece = drawn as Piece;

		rememberNode(piece, keyed(key));
		pieces.push(piece);
	}

	for (const key of keys) {
		add(key);
	}

	const page: object = {
		querySelectorAll: () => {
			counts.searches += 1;

			return pieces;
		},
	};

	return { page: page as Element, scroller, pieces, counts, add };
}

const KEYS = Array.from({ length: 40 }, (_, index) => `row-${index}`);

test('scrolling measures a few rows and looks for them once', () => {
	const { page, scroller, counts } = screen(KEYS);

	expect(chatPlace(page)).toEqual({ away: true, pastNew: false, top: 'row-0', bottom: 'row-4' });

	scroller.scrollTop = 410;
	counts.measured = 0;

	expect(chatPlace(page)).toMatchObject({ top: 'row-10', bottom: 'row-15' });
	expect(counts.searches).toBe(1);
	expect(counts.measured).toBeLessThanOrEqual(12);
});

test('rows that come, go or draw another message are noticed', () => {
	const { page, scroller, pieces, add } = screen(KEYS);

	scroller.scrollTop = KEYS.length * HEIGHT - VIEW;
	expect(chatPlace(page)).toMatchObject({ away: false, bottom: 'row-39' });

	add('row-40');
	scroller.scrollTop += HEIGHT;
	expect(chatPlace(page)?.bottom).toBe('row-40');

	pieces.pop()!.isConnected = false;
	scroller.scrollTop -= HEIGHT;
	expect(chatPlace(page)?.bottom).toBe('row-39');

	rememberNode(pieces[pieces.length - 1], keyed('edited'));
	expect(chatPlace(page)?.bottom).toBe('edited');
});

test('the line above the new messages is passed once it leaves the top', () => {
	const { page, scroller } = screen(['row-0', 'new-messages', ...KEYS.slice(1)]);

	expect(chatPlace(page)?.pastNew).toBe(false);

	scroller.scrollTop = 3 * HEIGHT;

	expect(chatPlace(page)?.pastNew).toBe(true);
});
