import { describe, expect, test } from 'bun:test';

import type { DrawLabel, DrawRun } from '~/playground/engine/preview';
import { lineStart, wrapRuns } from '~/playground/sim/label-runs';

const plain: DrawRun = {
	text: '',
	color: null,
	bold: false,
	monospace: false,
	background: null,
	image: null,
};
const measure = (text: string) => text.length * 10;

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
		align,
	};
}

describe('wrapRuns', () => {
	test('breaks between words and drops the space at the break', () => {
		const lines = wrapRuns(labelOf([{ text: 'one two three' }]), 80, measure);

		expect(lines.map((line) => line.pieces.map((piece) => piece.text).join(''))).toEqual([
			'one two',
			'three',
		]);
		expect(lines[0]?.width).toBe(70);
	});

	test('breaks inside a word wider than the line', () => {
		const lines = wrapRuns(labelOf([{ text: 'go abcdefgh' }]), 50, measure);

		expect(lines.map((line) => line.pieces.map((piece) => piece.text).join(''))).toEqual([
			'go',
			'abcde',
			'fgh',
		]);
	});

	test('ends in an ellipsis at the line limit', () => {
		const lines = wrapRuns(labelOf([{ text: 'one two three' }], 'left', 1), 100, measure);

		expect(lines.map((line) => line.pieces.map((piece) => piece.text).join(''))).toEqual([
			'one two t…',
		]);
	});

	test('keeps runs apart and honours newlines', () => {
		const lines = wrapRuns(
			labelOf([{ text: 'a ' }, { text: 'b', bold: true }, { text: '\nc' }]),
			200,
			measure,
		);

		expect(lines).toHaveLength(2);
		expect(lines[0]?.pieces.map((piece) => [piece.text, piece.x, piece.run.bold])).toEqual([
			['a ', 0, false],
			['b', 20, true],
		]);
		expect(lines[1]?.pieces[0]?.text).toBe('c');
	});

	test('aligns lines in their box', () => {
		const label = labelOf([{ text: 'abc' }], 'center');
		const [line] = wrapRuns(label, 100, measure);

		expect(lineStart(label, line!, 100)).toBe(35);
		expect(lineStart({ ...label, align: 'right' }, line!, 100)).toBe(70);
	});
});
