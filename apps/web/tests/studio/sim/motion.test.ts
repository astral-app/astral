import { expect, mock, test } from 'bun:test';

mock.module('~/studio/engine/engine', () => ({ engine: {} }));
mock.module('../../../../../target/studio/painter.js', () => ({
	default: () => undefined,
	Gpu: {},
}));
mock.module('../../../../../target/studio/discord-icons.pack?url', () => ({ default: '' }));

const { bounced, given, taken } = await import('~/studio/sim/list-bounce');
const { SHEET, STEP_SLIDE, remaining, springTiming } = await import('~/studio/sim/motion-curves');
const { replyTravel } = await import('~/studio/sim/reply-swipe');

const SHEET_ON_A_PHONE = [
	[75.8, 0.4316],
	[117.8, 0.1597],
	[175.8, 0.0023],
	[225.8, -0.021],
	[309.8, -0.008],
] as const;
const LIST_ON_A_PHONE = [
	[0, 84.67],
	[50, 56],
	[100, 37],
	[200, 15.33],
	[400, 2.2],
] as const;
const REPLY_ON_A_PHONE = [
	[45, 35],
	[84, 74],
	[96, 85.97],
	[108, 97.28],
	[120, 107.02],
] as const;

test('a sheet swings like it does on a phone', () => {
	for (const [elapsed, left] of SHEET_ON_A_PHONE) {
		expect(Math.abs(remaining(SHEET, elapsed) - left)).toBeLessThan(0.005);
	}
});

test('what leaves stops as it arrives, and what comes swings past', () => {
	const shares = (easing: string) => easing.slice(7, -1).split(', ').map(Number);

	expect(Math.max(...shares(springTiming(SHEET).easing))).toBeCloseTo(1.021, 2);
	expect(Math.max(...shares(springTiming(SHEET, 0, true).easing))).toBe(1);
	expect(springTiming(SHEET, 0, true).duration).toBeLessThan(200);
	expect(springTiming(SHEET, 12, true).duration).toBeLessThan(
		springTiming(SHEET, 0, true).duration,
	);
});

test('a list past its end comes back like it does on a phone', () => {
	for (const [elapsed, pull] of LIST_ON_A_PHONE) {
		expect(Math.abs(bounced(84.67, -0.68, elapsed) - pull)).toBeLessThan(1.5);
	}

	expect(given(190, 681)).toBeCloseTo(90.6, 0);
	expect(taken(given(190, 681), 681)).toBeCloseTo(190, 5);
});

test('a message follows the finger like it does on a phone', () => {
	for (const [finger, message] of REPLY_ON_A_PHONE) {
		expect(Math.abs(replyTravel(finger) - message)).toBeLessThan(0.2);
	}
});

test('an android page covers most of its short way at once', () => {
	const stops = [...STEP_SLIDE.easing.matchAll(/([\d.]+) ([\d.]+)%/gu)].map(
		([, share, time]) => [Number(time) / 100, Number(share)] as const,
	);
	const shareAt = (time: number) => stops.find(([stop]) => stop >= time)?.[1] ?? 1;

	expect(shareAt(0.1666)).toBeCloseTo(0.4, 1);
	expect(shareAt(0.25)).toBeGreaterThan(0.75);
	expect(stops.at(-1)).toEqual([1, 1]);
});
