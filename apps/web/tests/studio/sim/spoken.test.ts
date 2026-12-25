import { expect, test } from 'bun:test';

import type { JsonObject } from '../../../src/json';
import type { ScreenNode } from '../../../src/studio/engine/phone';
import { placeAfter } from '../../../src/studio/sim/phone-focus';
import { piecesOf, saidBy, spokenAttributes, spokenField } from '../../../src/studio/sim/spoken';

let nextId = 1;

function text(words: string, props: JsonObject = {}): ScreenNode {
	return { id: nextId++, kind: 'text', props: { text: words, ...props }, children: [] };
}

test('what a node says becomes the attributes its role can carry', () => {
	expect(
		spokenAttributes({ role: 'button', name: 'Send', selected: true, stop: true, order: 4 }),
	).toMatchObject({
		role: 'button',
		tabindex: '-1',
		'data-order': '4',
		'aria-label': 'Send',
		'aria-current': 'true',
	});
	expect(spokenAttributes({ role: 'tab', selected: true })).toMatchObject({
		'aria-selected': 'true',
		'aria-current': undefined,
	});
	expect(spokenAttributes({ role: 'slider', slider: { value: 2, steps: 5 } })).toMatchObject({
		'aria-valuemax': '5',
		'aria-valuenow': '2',
	});
});

test('a node the screen leaves out is silent and out of reach', () => {
	const covered = saidBy({}, text('Below'));

	expect(spokenAttributes(covered)).toMatchObject({
		'aria-hidden': 'true',
		role: undefined,
		tabindex: undefined,
	});
	expect(spokenField(covered).tabindex).toBe('-1');
	expect(spokenField({ name: 'Message', stop: true }).tabindex).toBe('0');
});

test('a screen without a phone behind it adds nothing', () => {
	const shown = Object.values(spokenAttributes(saidBy(undefined, text('Hello'))));

	expect(shown.every((value) => value === undefined)).toBe(true);
});

test('links in a text are pieces of their own', () => {
	const linked = text('', { spans: [{ text: 'See ' }, { text: 'this', link: 'https://a.b' }] });

	expect(piecesOf(linked)).toEqual([
		{ text: 'See ', link: undefined },
		{ text: 'this', link: 'https://a.b' },
	]);
	expect(piecesOf(text('Hi', { accessibilityLabel: 'Hello' }))).toEqual([{ text: 'Hello' }]);
});

test('arrows, Home and End move between stops and stay inside them', () => {
	expect(placeAfter('ArrowDown', -1, 3)).toBe(0);
	expect(placeAfter('ArrowRight', 2, 3)).toBe(2);
	expect(placeAfter('ArrowUp', 0, 3)).toBe(0);
	expect(placeAfter('End', 0, 3)).toBe(2);
	expect(placeAfter('Home', 2, 3)).toBe(0);
	expect(placeAfter('a', 1, 3)).toBeUndefined();
	expect(placeAfter('End', -1, 0)).toBeUndefined();
});
