import { expect, test } from 'bun:test';

import { displaySize, SHAPES } from '~/studio/phone-size';

test('a turned phone has side insets and an upright one has none', () => {
	expect(displaySize('ios', 'landscape')).toMatchObject({ left: 59, right: 59 });
	expect(displaySize('android', 'landscape').left).toBeGreaterThan(0);
	expect(displaySize('ios').left).toBeUndefined();
});

test('every shape of the iPhone Duo has a hinge, and no other shape does', () => {
	for (const platform of ['ios', 'android'] as const) {
		for (const { shape } of SHAPES[platform]) {
			expect(displaySize(platform, shape).fold !== undefined).toBe(shape.startsWith('duo-'));
		}
	}

	expect(displaySize('ios', 'duo-half').fold?.state).toBe('half_opened');
});

test('a tablet and a foldable name their own model', () => {
	expect(displaySize('ios', 'ipad').model).toBe('iPad13,16');
	expect(displaySize('ios', 'duo-open').model).toBe('iPhone19,4');
	expect(displaySize('ios').model).toBeUndefined();
});
