import { describe, expect, test } from 'bun:test';

import { postFrames, takeFrames, wasTaken } from '~/studio/engine/frame-mailbox';
import type { PhoneFrame } from '~/studio/engine/phone-worker';

function frame(page: number): PhoneFrame {
	return {
		tree: null,
		page,
		depth: 0,
		route: 'chat',
		motion: null,
		taps: [],
		holds: [],
		spoken: {},
		activity: 0,
	};
}

describe('frame mailbox', () => {
	test('hands written frames to the painter once', () => {
		const mailbox = new SharedArrayBuffer(16 + 4096);

		expect(postFrames(mailbox, [frame(1), frame(2)])).toBe(true);
		expect(wasTaken(mailbox)).toBe(false);

		const taken = takeFrames(mailbox, 0);

		expect(taken?.frames.map(({ page }) => page)).toEqual([1, 2]);
		expect(wasTaken(mailbox)).toBe(true);
		expect(takeFrames(mailbox, taken?.sequence ?? 0)).toBeUndefined();
	});

	test('replaces frames the painter has not read', () => {
		const mailbox = new SharedArrayBuffer(16 + 4096);

		postFrames(mailbox, [frame(1)]);
		postFrames(mailbox, [frame(1), frame(2)]);

		expect(takeFrames(mailbox, 0)?.frames.map(({ page }) => page)).toEqual([1, 2]);
	});

	test('refuses frames larger than the mailbox', () => {
		const mailbox = new SharedArrayBuffer(16 + 8);

		expect(postFrames(mailbox, [frame(1)])).toBe(false);
		expect(takeFrames(mailbox, 0)).toBeUndefined();
	});
});
