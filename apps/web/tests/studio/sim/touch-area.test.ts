import { describe, expect, test } from 'bun:test';

import { asksForTouches, TouchArea } from '~/studio/sim/touch-area';

const BOX = { left: 100, top: 50, width: 200, height: 80 };
const element = { getBoundingClientRect: () => BOX } as unknown as Element;

function pointer(pointerId: number, clientX: number, clientY: number) {
	return { pointerId, clientX, clientY };
}

describe('a touch area', () => {
	test('is a node with the identifier of one', () => {
		expect(asksForTouches('astral.touch.1:pad:2')).toBe(true);
		expect(asksForTouches('astral.tap.1:pad:2')).toBe(false);
		expect(asksForTouches(undefined)).toBe(false);
	});

	test('measures fingers from its corner until all are lifted', () => {
		const touching = new TouchArea('astral.touch.1:pad:2', element, 2);

		expect(touching.area).toEqual({
			identifier: 'astral.touch.1:pad:2',
			width: 100,
			height: 40,
		});
		expect(touching.follow('move', pointer(1, 120, 70))).toBeUndefined();
		expect(touching.follow('down', pointer(1, 120, 70))).toEqual({
			id: 1,
			phase: 'down',
			x: 10,
			y: 10,
		});
		touching.follow('down', pointer(2, 140, 90));
		touching.follow('up', pointer(1, 80, 70));
		expect(touching.isOver).toBe(false);
		expect(touching.follow('up', pointer(2, 140, 90))?.phase).toBe('up');
		expect(touching.isOver).toBe(true);
	});
});
