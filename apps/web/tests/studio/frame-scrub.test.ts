import { describe, expect, test } from 'bun:test';

import type { ActivityEntry } from '~/studio/activity';
import type { PhoneFrame } from '~/studio/engine/phone';

import { callsOfFrame, frameAge, keepRecent, type RecentFrame } from '~/studio/sim/frame-scrub';

const frame = (activity: number) => ({ activity }) as unknown as PhoneFrame;
const call = (id: number): ActivityEntry => ({
	id,
	run: 1,
	plugin: 'p',
	at: id,
	kind: 'call',
	path: `astral.f${id}`,
	arguments: [],
});

describe('frame scrubber', () => {
	test('keeps only the last ten seconds of frames', () => {
		let recent: RecentFrame[] = [];

		for (const at of [0, 4000, 9000, 12_000]) {
			recent = keepRecent(recent, { at, frame: frame(at) });
		}

		expect(recent.map((kept) => kept.at)).toEqual([4000, 9000, 12_000]);
	});

	test('a frame owns the calls made since the frame before it', () => {
		const recent = [3, 5, 5, 8].map((activity, at) => ({
			at: at * 100,
			frame: frame(activity),
		}));
		const entries = [2, 3, 4, 5, 6, 7, 8, 9].map(call);

		expect(callsOfFrame(recent, 1, entries).map((entry) => entry.id)).toEqual([4, 5]);
		expect(callsOfFrame(recent, 2, entries)).toEqual([]);
		expect(callsOfFrame(recent, 3, entries).map((entry) => entry.id)).toEqual([6, 7, 8]);
		expect(frameAge(recent, 1)).toBe('-0.2 s');
		expect(frameAge(recent, 3)).toBe('now');
	});
});
