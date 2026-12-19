import { describe, expect, test } from 'bun:test';

import { runOnLanes, workerCount } from '~/studio/testing/test-pool';

describe('test pool', () => {
	test('uses a worker per core, at most four and never more than the jobs', () => {
		expect(workerCount(2, 16)).toBe(2);
		expect(workerCount(10, 16)).toBe(4);
		expect(workerCount(10, 3)).toBe(3);
		expect(workerCount(0, 0)).toBe(1);
	});

	test('runs jobs side by side and returns them in order', async () => {
		let running = 0;
		let most = 0;
		const finished: number[] = [];
		const results = await runOnLanes(
			[30, 5, 20, 10],
			2,
			async (delay, lane) => {
				running += 1;
				most = Math.max(most, running);
				await Bun.sleep(delay);
				running -= 1;

				return `${delay}@${lane}`;
			},
			(index) => finished.push(index),
		);

		expect(most).toBe(2);
		expect(results.map((result) => result.split('@')[0])).toEqual(['30', '5', '20', '10']);
		expect(finished.toSorted()).toEqual([0, 1, 2, 3]);
		expect(finished[0]).toBe(1);
	});
});
