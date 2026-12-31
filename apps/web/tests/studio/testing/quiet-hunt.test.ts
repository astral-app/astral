import { describe, expect, test } from 'bun:test';

import type { Attempt, Crash } from '~/studio/testing/hunt';
import { withFailed } from '~/studio/testing/learned-steps';
import { bugMarks, hasRoom, longestHunt } from '~/studio/testing/quiet-hunt';

const attempt = (seed: number): Attempt => ({ seed, deeds: [] });

const crash = (chunk: string, line: number | null): Crash => ({
	failure: { stage: 'event', message: 'attempt to index nil\nstack', chunk, line },
	attempt: attempt(1),
	trial: 1,
});

describe('the quiet bug finder', () => {
	test('is off by default on small and touch devices', () => {
		expect(hasRoom({ hardwareConcurrency: 8, deviceMemory: 8 }, false)).toBe(true);
		expect(hasRoom({ hardwareConcurrency: 8 }, false)).toBe(true);
		expect(hasRoom({ hardwareConcurrency: 8 }, true)).toBe(false);
		expect(hasRoom({ hardwareConcurrency: 4 }, false)).toBe(false);
		expect(hasRoom({ hardwareConcurrency: 8, deviceMemory: 4 }, false)).toBe(false);
	});

	test('rests on battery and is short where the browser does not tell', () => {
		expect(longestHunt(false)).toBe(0);
		expect(longestHunt(undefined)).toBeLessThan(longestHunt(true));
		expect(longestHunt(undefined)).toBeGreaterThan(0);
	});

	test('marks lines of main.lua only', () => {
		const marks = bugMarks(
			[crash('studio.addon', 4), crash('studio.addon/lib', 9), crash('studio.addon', null)],
			'studio.addon',
		);

		expect(marks.map(({ line }) => line)).toEqual([4]);
		expect(marks[0]?.message).toContain('attempt to index nil');
		expect(marks[0]?.message).not.toContain('stack');
	});

	test('keeps each failing way once, the newest first', () => {
		const kept = withFailed([attempt(2), attempt(1)], [attempt(1), attempt(3)]);

		expect(kept.map(({ seed }) => seed)).toEqual([2, 1, 3]);
	});
});
