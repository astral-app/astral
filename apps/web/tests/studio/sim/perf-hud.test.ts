import { describe, expect, test } from 'bun:test';

import { isSlowFrame, summarize } from '~/studio/sim/perf-hud';

describe('performance overlay', () => {
	test('turns a window of frames into rates and times', () => {
		expect(summarize([16, 17, 16, 50], 0.5, 3, 30)).toEqual({
			fps: 8,
			frameMs: 24.8,
			worstMs: 50,
			simFrames: 6,
			changed: 10,
		});
	});

	test('reads an empty window as zero', () => {
		expect(summarize([], 0, 0, 0)).toEqual({
			fps: 0,
			frameMs: 0,
			worstMs: 0,
			simFrames: 0,
			changed: 0,
		});
	});

	test('flags frames slower than 30 fps', () => {
		expect(isSlowFrame(16.7)).toBe(false);
		expect(isSlowFrame(40)).toBe(true);
	});
});
