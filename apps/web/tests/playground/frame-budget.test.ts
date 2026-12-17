import { expect, test } from 'bun:test';

import { summed } from '~/playground/frame-budget';

test('frames are summed up by their middle, their slow end and their worst', () => {
	const costs = Array.from({ length: 100 }, (_, index) => 100 - index);

	expect(summed('scroll', costs)).toEqual({
		kind: 'scroll',
		frames: 100,
		median: 51,
		high: 96,
		worst: 100,
	});
	expect(summed('switch', []).high).toBe(0);
});
