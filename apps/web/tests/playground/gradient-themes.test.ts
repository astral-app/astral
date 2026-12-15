import { describe, expect, test } from 'bun:test';

import { type GradientPreset, gradientColorAt, withGradient } from '~/playground/gradient-themes';

const PRESET: GradientPreset = {
	id: 'mint_apple',
	name: 'Mint Apple',
	theme: 'light',
	angle: 180,
	midpoint: 50,
	colors: ['START', 'END'],
	positions: [0, 100],
};

const PALETTE = {
	tokens: { BACKGROUND_BASE_LOW: 'FFFFFFFF', TEXT_DEFAULT: 'FF000000' },
	raw: { START: 'FF000000', END: 'FFFF0000' },
};

describe('gradient themes', () => {
	test('interpolates between the stops and clamps past the ends', () => {
		expect(gradientColorAt(PALETTE, PRESET, 50)).toEqual({ a: 255, r: 127.5, g: 0, b: 0 });
		expect(gradientColorAt(PALETTE, PRESET, -5)).toEqual({ a: 255, r: 0, g: 0, b: 0 });
		expect(gradientColorAt(PALETTE, PRESET, 120)).toEqual({ a: 255, r: 255, g: 0, b: 0 });
	});

	test('tints only the background tokens, by the light share', () => {
		const tinted = withGradient(PALETTE, PRESET);

		expect(tinted.tokens.BACKGROUND_BASE_LOW).toBe('FFCC9999');
		expect(tinted.tokens.TEXT_DEFAULT).toBe('FF000000');
	});
});
