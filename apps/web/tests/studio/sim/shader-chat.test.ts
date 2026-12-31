import { expect, test } from 'bun:test';

import { chatNumbers, messageGap, WAVE_MS, wavePace } from '~/studio/sim/shader-chat';

test('a livelier pretend chat gets messages more often, a silent one none', () => {
	expect(messageGap(0)).toBe(Infinity);
	expect(messageGap(1)).toBe(1000);
	expect(messageGap(0.2)).toBeGreaterThan(messageGap(0.8));
});

test('a shader reads the liveliness, the quiet seconds and how many people type', () => {
	expect(chatNumbers(0.5, 1500)).toEqual([0.5, 1.5, 2]);
});

test('a waiting shader slows down until it stands still', () => {
	expect(wavePace(0)).toBe(1);
	expect(wavePace(WAVE_MS / 2)).toBe(0.25);
	expect(wavePace(WAVE_MS * 2)).toBe(0);
});
