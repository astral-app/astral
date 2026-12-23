import { expect, test } from 'bun:test';

import { UPRIGHT, gravityOf, rotationBetween } from '../src/studio/sim/tilt';

test('gravity follows how the phone is held', () => {
	const upright = gravityOf(UPRIGHT);
	const flat = gravityOf({ pitch: 0, roll: 0 });
	const onItsSide = gravityOf({ pitch: 0, roll: 90 });

	expect(upright.y).toBeCloseTo(-1);
	expect(upright.z).toBeCloseTo(0);
	expect(flat.z).toBeCloseTo(-1);
	expect(onItsSide.x).toBeCloseTo(1);
});

test('turning the phone reads as rotation', () => {
	const turned = rotationBetween({ pitch: 0, roll: 0 }, { pitch: 90, roll: 0 }, 500);

	expect(turned.x).toBeCloseTo(Math.PI);
	expect(turned.y).toBe(0);
});
