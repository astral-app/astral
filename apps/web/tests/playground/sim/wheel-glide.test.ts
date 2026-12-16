import { expect, test } from 'bun:test';

import { approach } from '~/playground/sim/wheel-glide';

const FRAME = 1000 / 60;

test('a glide covers the same ground in one long frame as in two short ones', () => {
	const twice = approach(approach(0, 300, FRAME), 300, FRAME);

	expect(approach(0, 300, FRAME * 2)).toBeCloseTo(twice, 6);
});

test('a glide lands exactly on its target and stays there', () => {
	let offset = 0;

	for (let frame = 0; frame < 30; frame += 1) {
		offset = approach(offset, 120, FRAME);
	}

	expect(offset).toBe(120);
	expect(approach(offset, 120, FRAME)).toBe(120);
});
