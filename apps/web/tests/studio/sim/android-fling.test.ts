import { describe, expect, test } from 'bun:test';

import { androidFling, flingTravel } from '~/studio/sim/android-fling';

describe('Android fling', () => {
	test('carries a 1000 pt/s fling about 181 pt over about 555 ms, as OverScroller does', () => {
		const { duration, distance } = androidFling(1);

		expect(duration).toBeCloseTo(555, 0);
		expect(distance).toBeCloseTo(181, 0);
	});

	test('flings the other way with the same length', () => {
		const forward = androidFling(2);
		const back = androidFling(-2);

		expect(back.duration).toBeCloseTo(forward.duration, 6);
		expect(back.distance).toBeCloseTo(-forward.distance, 6);
	});

	test('a faster fling goes further and lasts longer', () => {
		expect(androidFling(3).distance).toBeGreaterThan(androidFling(1).distance);
		expect(androidFling(3).duration).toBeGreaterThan(androidFling(1).duration);
	});

	test('the spline starts at rest, ends at the full distance and only moves forward', () => {
		expect(flingTravel(0)).toBe(0);
		expect(flingTravel(1)).toBeCloseTo(1, 10);

		for (let step = 1; step <= 10; step += 1) {
			expect(flingTravel(step / 10)).toBeGreaterThan(flingTravel((step - 1) / 10));
		}
	});

	test('a still finger does not fling', () => {
		expect(androidFling(0)).toEqual({ duration: 0, distance: 0 });
	});
});
