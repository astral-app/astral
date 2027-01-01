import { describe, expect, test } from 'bun:test';

import type { DrawRun } from '~/studio/engine/preview';
import { textOf, wordIn } from '~/studio/sim/clicked-word';
import type { PlacedLine } from '~/studio/sim/label-runs';

const RUN: DrawRun = {
	text: '',
	color: null,
	weight: null,
	scale: 1,
	italic: false,
	underline: false,
	strike: false,
	monospace: false,
	background: null,
	chip: null,
	advance: null,
	emoji: null,
	image: null,
};
const TEXT = 'no yes/no no';
const LINES: PlacedLine[] = [
	{
		left: 10,
		height: 20,
		pieces: [
			{ text: 'no', x: 0, width: 20, run: RUN },
			{ text: ' ', x: 20, width: 5, run: RUN },
			{ text: 'yes/no', x: 25, width: 60, run: RUN },
		],
	},
	{ left: 0, height: 20, pieces: [{ text: 'no', x: 0, width: 20, run: RUN }] },
];

describe('wordIn', () => {
	test('finds a word by its place in the line', () => {
		expect(wordIn(TEXT, LINES, { x: 12, y: 5 })).toEqual({ before: '', word: 'no' });
	});

	test('tells the words of one piece apart', () => {
		expect(wordIn(TEXT, LINES, { x: 85, y: 5 })).toEqual({ before: 'no yes/', word: 'no' });
	});

	test('finds the same word on the next line', () => {
		expect(wordIn(TEXT, LINES, { x: 5, y: 25 })).toEqual({
			before: 'no yes/no ',
			word: 'no',
		});
	});

	test('finds nothing beside the text', () => {
		expect(wordIn(TEXT, LINES, { x: 200, y: 5 })).toBeUndefined();
	});
});

describe('textOf', () => {
	test('joins the spans of a styled text', () => {
		const node = {
			kind: 'text',
			props: { spans: [{ text: 'a ' }, { text: 'b' }] },
			children: [],
		};

		expect(textOf(node)).toBe('a b');
	});
});
