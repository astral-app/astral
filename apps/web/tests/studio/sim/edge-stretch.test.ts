import { describe, expect, test } from 'bun:test';

import {
	drawnStretch,
	reachedBy,
	scrollOrStretch,
	sprung,
	stretchOf,
	takesThrow,
} from '~/studio/sim/edge-stretch';

function list(scrollTop: number): HTMLElement {
	return Object.assign(new EventTarget(), {
		scrollTop,
		scrollHeight: 1000,
		clientHeight: 400,
	}) as unknown as HTMLElement;
}

describe('Android edge stretch', () => {
	test('a full pull is drawn about three percent larger, from the end that was pulled', () => {
		expect(drawnStretch(0)).toBeCloseTo(0, 10);
		expect(drawnStretch(-1)).toBeCloseTo(0.032, 3);
		expect(drawnStretch(1)).toBeCloseTo(-0.032, 3);
		expect(drawnStretch(-0.2)).toBeGreaterThan(0.2 * drawnStretch(-1));
	});

	test('a finger scrolls first, then stretches, and gives the stretch back before scrolling', () => {
		const element = list(560);

		scrollOrStretch(element, 'y', 120);
		expect(element.scrollTop).toBe(600);
		expect(stretchOf(element)).toEqual([0, 0.2]);

		scrollOrStretch(element, 'y', -50);
		expect(element.scrollTop).toBe(600);
		expect(reachedBy(element, 'y')).toBeCloseTo(630, 6);

		scrollOrStretch(element, 'y', -50);
		expect(element.scrollTop).toBe(580);
		expect(stretchOf(element)[1]).toBe(0);
	});

	test('a stretch takes a weak throw and lets a strong one scroll away', () => {
		const element = list(0);

		scrollOrStretch(element, 'y', -100);

		expect(takesThrow(element, 'y', 0)).toBe(true);
		expect(takesThrow(element, 'y', 1)).toBe(true);
		expect(takesThrow(element, 'y', -0.3)).toBe(true);
		expect(takesThrow(element, 'y', -3)).toBe(false);
	});

	test('the spring swells after hitting the end and comes to rest without crossing it', () => {
		let spring = sprung({ distance: 0, velocity: 13_000 }, 0);
		let peak = 0;
		let steps = 0;

		expect(spring.velocity).toBeCloseTo(13_000, 6);

		while ((spring.distance > 0 || spring.velocity > 0) && steps < 200) {
			spring = sprung(spring, 1 / 60);
			peak = Math.max(peak, spring.distance);
			expect(spring.distance).toBeGreaterThanOrEqual(0);
			steps += 1;
		}

		expect(peak).toBeGreaterThan(150);
		expect(peak).toBeLessThan(250);
		expect(steps).toBeLessThan(40);
	});
});
