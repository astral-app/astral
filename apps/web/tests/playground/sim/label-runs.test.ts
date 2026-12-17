import { describe, expect, test } from 'bun:test';

import type { DrawLabel, DrawRun } from '~/playground/engine/preview';
import { lineStart, measuredText, runAt, wrapRuns } from '~/playground/sim/label-runs';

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
		indent: 0,
		align,
	};
}

describe('wrapRuns', () => {
	test('breaks a link after a slash and a word after its hyphen', () => {
		const texts = (text: string) =>
			wrapRuns(labelOf([{ text }]), 160, measure).map((line) =>
				line.pieces.map((piece) => piece.text).join(''),
			);

		expect(texts('see https://a.b/0xQ')).toEqual(['see https://a.b/', '0xQ']);
		expect(texts('some teen-telenovela')).toEqual(['some teen-', 'telenovela']);
	});

	test('keeps the spaces at both ends of a single line', () => {
		const [line] = wrapRuns(labelOf([{ text: ' a ' }]), 100, measure);

		expect(line.pieces.map((piece) => piece.text)).toEqual([' a ']);
	});

	test('gives large emoji a line of their own height and wraps between them', () => {
		const fire = { text: '🔥', emoji: { size: 48, width: 52 } };
		const lines = wrapRuns(labelOf([fire, fire, fire]), 110, measure);

		expect(lines.map((line) => line.pieces.length)).toEqual([2, 1]);
		expect(lines.map((line) => [line.width, line.height])).toEqual([
			[104, 48],
			[52, 48],
		]);
	});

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
			labelOf([{ text: 'a ' }, { text: 'b', weight: 700 }, { text: '\nc' }]),
			200,
			measure,
		);

		expect(lines).toHaveLength(2);
		expect(lines[0]?.pieces.map((piece) => [piece.text, piece.x, piece.run.weight])).toEqual([
			['a ', 0, null],
			['b', 20, 700],
		]);
		expect(lines[1]?.pieces[0]?.text).toBe('c');
	});

	test('aligns lines in their box', () => {
		const label = labelOf([{ text: 'abc' }], 'center');
		const [line] = wrapRuns(label, 100, measure);

		expect(lineStart(label, line!, 100)).toBe(35);
		expect(lineStart({ ...label, align: 'right' }, line!, 100)).toBe(70);
	});

	test('indents the first line and grows a line with its picture', () => {
		const image = { uri: 'https://a/b.png', size: 48, tint: null };
		const label = { ...labelOf([{ text: 'one ' }, { image }, { text: ' two' }]), indent: 30 };
		const lines = wrapRuns(label, 100, measure);

		expect(lines.map(({ height, pieces }) => [height, pieces[0]?.x])).toEqual([
			[20, 30],
			[48, 0],
		]);
		expect(measuredText(label, measure).pieces).toEqual([
			['word', 30, 0],
			['space', 10, 0],
			['word', 48, 48],
			['space', 10, 0],
			['word', 30, 0],
		]);
	});

	test('keeps the parts of a tag chip on one line', () => {
		const chip = { height: 14, radius: 3 };
		const lines = wrapRuns(
			labelOf([
				{ text: 'name ' },
				{ chip, advance: 4 },
				{ chip, text: 'TAG' },
				{ chip, advance: 4 },
			]),
			70,
			measure,
		);

		expect(lines.map((line) => line.pieces.length)).toEqual([1, 3]);
	});
});

describe('runAt', () => {
	const label = labelOf([{ text: 'see ' }, { text: 'this link' }, { text: ' now' }]);
	const lines = wrapRuns(label, 100, measure);
	const [first, second] = lines;
	const at = (x: number, y: number) => runAt(lines, label, 100, { x, y })?.text;

	test('finds the run on each line a link wraps to', () => {
		expect(lines).toHaveLength(2);
		expect(at(5, 2)).toBe('see ');
		expect(at(45, 2)).toBe('this link');
		expect(at(5, (first?.height ?? 0) + 2)).toBe('this link');
	});

	test('finds nothing beside or under the words', () => {
		expect(at(99, 2)).toBeUndefined();
		expect(at(5, (first?.height ?? 0) + (second?.height ?? 0) + 5)).toBeUndefined();
	});
});
