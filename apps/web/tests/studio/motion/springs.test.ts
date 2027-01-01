import { describe, expect, test } from 'bun:test';

import {
	DEFAULT_SPRING,
	atSpeed,
	curveOf,
	handleOf,
	shareAt,
	springThrough,
} from '~/studio/motion/springs';

describe('springs', () => {
	test('a curve ends where the view rests', () => {
		for (const damping of [8, 27, 34.64, 90]) {
			const curve = curveOf({ ...DEFAULT_SPRING, damping });

			expect(curve[0].share).toBeCloseTo(0);
			expect(curve.at(-1)?.share).toBeCloseTo(1, 1);
		}
	});

	test('the handle sits on the highest point of a bouncy curve', () => {
		const spring = { mass: 2, stiffness: 200, damping: 9 };
		const handle = handleOf(spring);
		const highest = Math.max(...curveOf(spring).map(({ share }) => share));

		expect(shareAt(spring, handle.seconds)).toBeCloseTo(handle.share, 3);
		expect(highest).toBeCloseTo(handle.share, 2);
	});

	test('dragging the handle makes the spring that goes through it', () => {
		for (const handle of [
			{ seconds: 0.2, share: 1.3 },
			{ seconds: 0.5, share: 1.05 },
			{ seconds: 0.3, share: 1 },
		]) {
			const found = handleOf(springThrough(handle, 1));

			expect(found.seconds).toBeCloseTo(handle.seconds, 1);
			expect(found.share).toBeCloseTo(handle.share, 1);
		}
	});

	test('half the speed takes twice as long', () => {
		const spring = { mass: 1, stiffness: 180, damping: 12 };

		expect(shareAt(atSpeed(spring, 0.5), 0.4)).toBeCloseTo(shareAt(spring, 0.2));
	});
});
