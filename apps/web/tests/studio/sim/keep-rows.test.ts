import { expect, test } from 'bun:test';

import type { ScreenNode } from '~/studio/engine/phone';
import { rowsMovedBy } from '~/studio/sim/keep-rows';

const HEIGHT = 40;

function list(ids: number[]) {
	const rows = ids.map((id): ScreenNode => ({ id, kind: 'view', props: {}, children: [] }));

	const tree: ScreenNode = { id: 1, kind: 'list', props: {}, children: rows };

	return {
		tree,
		frames: Object.fromEntries(
			ids.map((_, index) => [
				String(index),
				[0, index * HEIGHT, 100, HEIGHT] as [number, number, number, number],
			]),
		),
	};
}

test('rows added above move the row at the top down by their height', () => {
	expect(rowsMovedBy(list([5, 6, 7]), list([3, 4, 5, 6, 7]), '', 50)).toBe(2 * HEIGHT);
});

test('rows taken away above move it up', () => {
	expect(rowsMovedBy(list([3, 4, 5, 6]), list([5, 6, 7]), '', 90)).toBe(-2 * HEIGHT);
});

test('a list whose top row is gone stays where it was', () => {
	expect(rowsMovedBy(list([1, 2]), list([8, 9]), '', 10)).toBe(0);
});
