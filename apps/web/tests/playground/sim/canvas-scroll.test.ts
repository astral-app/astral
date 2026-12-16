import { describe, expect, test } from 'bun:test';

import type { DrawScroller } from '~/playground/engine/preview';
import { scrolledBy, scrollerAt } from '~/playground/sim/canvas-scroll';

const outer: DrawScroller = {
	path: '0',
	viewport: [0, 0, 100, 200],
	offset: [0, 50],
	max: [0, 100],
};
const inner: DrawScroller = {
	path: '0.1',
	viewport: [0, 20, 100, 40],
	offset: [0, 0],
	max: [80, 0],
};

describe('scrollerAt', () => {
	test('picks the innermost scroller that can move that way', () => {
		expect(scrollerAt([outer, inner], 10, 30, 10, 0)).toBe(inner);
		expect(scrollerAt([outer, inner], 10, 30, 0, 10)).toBe(outer);
		expect(scrollerAt([outer, inner], 10, 300, 0, 10)).toBeUndefined();
	});
});

describe('scrolledBy', () => {
	test('keeps the offset inside the range', () => {
		expect(scrolledBy({}, outer, 0, 500)).toEqual({ '0': [0, 100] });
		expect(scrolledBy({}, outer, 0, -500)).toEqual({ '0': [0, 0] });
	});
});
