import { expect, test } from 'bun:test';

import { rowsInView } from '~/studio/sim/rows-in-view';

const HEIGHT = 40;
const ROWS = 60;

function edgesOf(index: number) {
	return { top: index * HEIGHT, bottom: (index + 1) * HEIGHT };
}

test('rows that show only in part are in view', () => {
	expect(rowsInView(ROWS, edgesOf, { top: 410, bottom: 790 })).toEqual([10, 19]);
});

test('rows that only touch the edge are not', () => {
	expect(rowsInView(ROWS, edgesOf, { top: 400, bottom: 800 })).toEqual([10, 19]);
});

test('a list scrolled past its rows has none in view', () => {
	expect(rowsInView(ROWS, edgesOf, { top: 5000, bottom: 5400 })).toBeUndefined();
	expect(rowsInView(ROWS, edgesOf, { top: -400, bottom: 0 })).toBeUndefined();
	expect(rowsInView(0, edgesOf, { top: 0, bottom: 400 })).toBeUndefined();
});

test('only a few rows are measured', () => {
	let measured = 0;

	rowsInView(
		ROWS,
		(index) => {
			measured += 1;

			return edgesOf(index);
		},
		{ top: 410, bottom: 790 },
	);

	expect(measured).toBeLessThanOrEqual(12);
});
