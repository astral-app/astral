import { describe, expect, test } from 'bun:test';

import { lineStart, runAt, type PlacedLine } from '~/studio/sim/label-runs';
import type { DrawLabel, DrawRun } from '~/studio/engine/preview';

const plain: DrawRun = {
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

function labelOf(
	runs: Partial<DrawRun>[],
	align = 'left',
	maxLines: number | null = null,
): DrawLabel {
	const full = runs.map((run) => ({ ...plain, ...run }));

	return {
		text: full.map((run) => run.text).join(''),
		runs: full,
		color: [1, 1, 1, 1],
		size: 16,
		weight: 400,
		line_height: null,
		max_lines: maxLines,
		indent: 0,
		align,
	};
}

function lineOf(label: DrawLabel, pieces: [index: number, text: string][]): PlacedLine {
	let x = 0;

	return {
		start: 0,
		height: 20,
		width: pieces.reduce((sum, [, text]) => sum + text.length * 10, 0),
		pieces: pieces.map(([index, text]) => {
			const piece = { text, x, width: text.length * 10, run: label.runs[index]! };

			x += piece.width;

			return piece;
		}),
	};
}

describe('lineStart', () => {
	test('aligns lines in their box', () => {
		const label = labelOf([{ text: 'abc' }], 'center');
		const line = lineOf(label, [[0, 'abc']]);

		expect(lineStart(label, line, 100)).toBe(35);
		expect(lineStart({ ...label, align: 'right' }, line, 100)).toBe(70);
	});
});

describe('runAt', () => {
	const label = labelOf([{ text: 'see ' }, { text: 'this link' }, { text: ' now' }]);
	const lines = [
		lineOf(label, [
			[0, 'see '],
			[1, 'this'],
		]),
		lineOf(label, [
			[1, 'link'],
			[2, ' now'],
		]),
	];
	const at = (x: number, y: number) => runAt(lines, label, 100, { x, y })?.text;

	test('finds the run on each line a link wraps to', () => {
		expect(at(5, 2)).toBe('see ');
		expect(at(45, 2)).toBe('this link');
		expect(at(5, 22)).toBe('this link');
	});

	test('finds nothing beside or under the words', () => {
		expect(at(99, 2)).toBeUndefined();
		expect(at(5, 45)).toBeUndefined();
	});
});
