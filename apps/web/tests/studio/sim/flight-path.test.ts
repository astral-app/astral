import { expect, test } from 'bun:test';

import { between, covering, dragged } from '~/studio/sim/flight-path';

const TILE = { left: 72, top: 200, width: 100, height: 100 };
const FULL = { left: 0, top: 300, width: 393, height: 221 };

test('a wide picture fills a square tile and keeps its shape', () => {
	const { left, top, width, height } = covering(TILE, 16 / 9);

	expect(height).toBeCloseTo(100);
	expect(width / height).toBeCloseTo(16 / 9);
	expect(left).toBeCloseTo((100 - width) / 2);
	expect(top).toBeCloseTo(0);
});

test('a picture flies from its tile to the full screen', () => {
	expect(between(TILE, FULL, 0)).toEqual(TILE);
	expect(between(TILE, FULL, 1)).toEqual(FULL);
	expect(between(TILE, FULL, 0.5).width).toBeCloseTo(246.5);
});

test('dragging a picture down shrinks it and lets the chat through', () => {
	expect(dragged(FULL, 0)).toEqual({ box: FULL, dim: 1 });

	const low = dragged(FULL, 200);

	expect(low.dim).toBeCloseTo(0.5);
	expect(low.box.width).toBeLessThan(FULL.width);
	expect(low.box.top).toBeGreaterThan(FULL.top + 200);
	expect(dragged(FULL, 4000).dim).toBe(0);
});
