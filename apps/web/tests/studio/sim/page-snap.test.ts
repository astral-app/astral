import { describe, expect, test } from 'bun:test';

import { restingPage, turned } from '~/studio/sim/page-snap';

const paged = (at: number) => ({ at, room: 800, page: 400 });

describe('page snap', () => {
	test('a slow release rests on the nearest page', () => {
		for (const platform of ['ios', 'android'] as const) {
			expect(restingPage(paged(150), 0, platform)).toBe(0);
			expect(restingPage(paged(250), 0, platform)).toBe(400);
			expect(restingPage(paged(640), 0, platform)).toBe(800);
		}
	});

	test('a flick turns one page and never leaves the set', () => {
		expect(restingPage(paged(60), 1, 'ios')).toBe(400);
		expect(restingPage(paged(460), -1, 'ios')).toBe(400);
		expect(restingPage(paged(780), 3, 'ios')).toBe(800);
		expect(restingPage(paged(60), 3, 'android')).toBe(400);
		expect(restingPage(paged(460), -3, 'android')).toBe(400);
		expect(restingPage(paged(780), 3, 'android')).toBe(800);
	});

	test('Android stays on the page when a weak throw would not carry far enough', () => {
		expect(restingPage(paged(20), 0.1, 'android')).toBe(0);
	});

	test('a turn starts where the finger left and ends on the page', () => {
		for (const platform of ['ios', 'android'] as const) {
			const turn = { from: 250, to: 400, velocity: 1, platform };

			expect(turned(turn, 0)).toBeCloseTo(250, 6);
			expect(turned(turn, 100)).toBeGreaterThan(250);
			expect(turned(turn, 100)).toBeLessThan(400);
			expect(turned(turn, 1000)).toBeCloseTo(400, 6);
		}
	});
});
