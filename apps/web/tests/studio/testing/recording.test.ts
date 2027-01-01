import { describe, expect, test } from 'bun:test';

import { type Block, draggedTo, stripSeconds } from '~/studio/testing/recording';

function block(at: number, seconds = 0): Block {
	return { track: 'time', kind: 'pause', label: '', at, seconds, placed: true };
}

describe('recording', () => {
	test('has room after the last block', () => {
		expect(stripSeconds([])).toBe(5);
		expect(stripSeconds([block(1), block(6, 2.5)])).toBe(11);
	});

	test('lands on twentieths of a second and never before the start', () => {
		expect(draggedTo(1, 80, 80)).toBe(2);
		expect(draggedTo(1, 7, 80)).toBe(1.1);
		expect(draggedTo(1, -400, 80)).toBe(0);
	});
});
