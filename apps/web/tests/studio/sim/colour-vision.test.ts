import { describe, expect, test } from 'bun:test';

import { COLOUR_VISIONS, type ColourVision, matrixValues } from '~/studio/sim/colour-vision';

const RED = [1, 0, 0];
const GREEN = [0, 1, 0];

function seen(kind: ColourVision, colour: number[]): number[] {
	const values = matrixValues(kind);

	return [0, 1, 2].map((row) =>
		colour.reduce((sum, channel, at) => sum + channel * (values[row * 5 + at] ?? 0), 0),
	);
}

function distance(first: number[], second: number[]): number {
	return Math.hypot(...first.map((channel, at) => channel - (second[at] ?? 0)));
}

describe('colour vision', () => {
	test('every kind keeps white, grey and transparency', () => {
		for (const { id } of COLOUR_VISIONS) {
			const values = matrixValues(id);

			expect(values).toHaveLength(20);
			expect(values.slice(15)).toEqual([0, 0, 0, 1, 0]);

			for (const channel of seen(id, [1, 1, 1])) {
				expect(channel).toBeCloseTo(1, 3);
			}
		}
	});

	test('red and green come closer without red or green cones', () => {
		const normal = distance(RED, GREEN);

		expect(distance(seen('deuteranopia', RED), seen('deuteranopia', GREEN))).toBeLessThan(
			normal / 2,
		);
		expect(distance(seen('protanopia', RED), seen('protanopia', GREEN))).toBeLessThan(normal);
	});
});
