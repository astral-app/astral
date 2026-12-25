import { describe, expect, test } from 'bun:test';

import { positionOf, voiceOf } from '~/studio/sim/call-sound';

describe('the sound of a call', () => {
	test('gives each person a voice of their own that stays the same', () => {
		const juniper = voiceOf('1300000000015000101');

		expect(voiceOf('1300000000015000101')).toEqual(juniper);
		expect(voiceOf('1300000000020000103').pitch).not.toBe(juniper.pitch);
		expect(juniper.pitch).toBeGreaterThan(80);
		expect(juniper.pitch).toBeLessThan(240);
	});

	test('comes from the side the tile is on, in front of the listener', () => {
		const [left, up, front] = positionOf([-0.5, 0.5]);
		const [right, down] = positionOf([0.5, -0.5]);

		expect(left).toBeLessThan(0);
		expect(right).toBeGreaterThan(0);
		expect(up).toBeGreaterThan(down);
		expect(front).toBeLessThan(0);
	});
});
