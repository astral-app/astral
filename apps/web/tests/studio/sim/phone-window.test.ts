import { afterEach, beforeEach, expect, mock, test } from 'bun:test';

import {
	afterPause,
	cancelFrame,
	movePhoneTo,
	requestFrame,
} from '../../../src/studio/sim/phone-window';

type Step = (now: number) => void;

function fakeWindow(started: number) {
	const steps = new Map<number, Step>();
	const timers = new Map<number, () => void>();
	let last = 0;

	return {
		steps,
		timers,
		performance: { timeOrigin: started, now: () => 0 },
		requestAnimationFrame(step: Step) {
			steps.set(++last, step);

			return last;
		},
		cancelAnimationFrame: (frame: number) => steps.delete(frame),
		setTimeout(step: () => void) {
			timers.set(++last, step);

			return last;
		},
		clearTimeout: (timer: number) => timers.delete(timer),
	};
}

const kept = globalThis.window;
let page = fakeWindow(performance.timeOrigin);
let floating = fakeWindow(performance.timeOrigin + 1000);

beforeEach(() => {
	page = fakeWindow(performance.timeOrigin);
	floating = fakeWindow(performance.timeOrigin + 1000);
	globalThis.window = page as unknown as typeof globalThis.window;
	movePhoneTo(floating as unknown as Window);
});

afterEach(() => {
	movePhoneTo(undefined);
	globalThis.window = kept;
});

test('a frame runs once, from whichever window draws first, in the page time', () => {
	const step = mock((now: number) => now);

	requestFrame(step);
	[...floating.steps.values()].forEach((run) => run(5));

	expect(step.mock.calls).toEqual([[1005]]);
	expect(page.steps.size).toBe(0);
});

test('a frame called off runs in neither window', () => {
	cancelFrame(requestFrame(() => undefined));

	expect(page.steps.size + floating.steps.size).toBe(0);
});

test('a pause ends once and can be called off', () => {
	const step = mock(() => undefined);

	afterPause(step, 100);
	[...page.timers.values()].forEach((run) => run());

	expect(step).toHaveBeenCalledTimes(1);
	expect(floating.timers.size).toBe(0);

	afterPause(step, 100)();

	expect(page.timers.size + floating.timers.size).toBe(0);
});
