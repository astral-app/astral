import { expect, test } from 'bun:test';

import { flakeCount, pictureSize } from '~/studio/snow/snowfall';
import { FLAKE_ARMS } from '~/studio/snow/snowflake';

test('small flakes are dots and larger ones crystals', () => {
	expect(pictureSize(3)).toBe(0);
	expect(pictureSize(9)).toBe(16);
	expect(pictureSize(40)).toBe(64);
	expect(pictureSize(5000)).toBe(512);
});

test('fewer flakes fall over a smaller window', () => {
	expect(flakeCount(1920, 1080)).toBe(420);
	expect(flakeCount(375, 812)).toBeLessThan(100);
	expect(flakeCount(7680, 4320)).toBe(600);
});

test('every arm is mirrored along its middle', () => {
	for (const arm of FLAKE_ARMS) {
		const sum = arm.reduce((total, { to }) => total + to[1], 0);

		expect(Math.abs(sum)).toBeLessThan(1e-9);
	}
});
