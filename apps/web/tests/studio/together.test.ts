import { expect, test } from 'bun:test';

import type { PhoneEffect, PhoneFrame } from '~/studio/engine/phone';
import {
	type Companion,
	Together,
	type TogetherNews,
	type TogetherPhone,
	describeParting,
} from '~/studio/together';

type Asked = { command?: string; step?: unknown; same_language?: boolean; on?: boolean };

const STEP = { deed: { kind: 'press', identifier: 'send', after: 0, hold: false }, label: 'Send' };
const DIFFERENCE = {
	anchor: 'message.content:~7',
	left: {
		anchor: 'message.content:~7',
		kind: 'view',
		text: '1×',
		label: 'Playback speed 1×',
		pressable: true,
	},
	right: null,
	call: { call: 'set_audio_rate', left: 'true', right: 'false' },
};

function fakePhone(answer: (name: string, asked: Asked) => unknown) {
	const listeners = new Set<(effect: PhoneEffect) => void>();
	const asked: Asked[] = [];
	const phone = {
		on: true,
		tool: async (name: string, input: Asked) => {
			asked.push(input);

			return answer(name, input);
		},
		onEffect: (listener: (effect: PhoneEffect) => void) => {
			listeners.add(listener);

			return () => listeners.delete(listener);
		},
		onFrame: (_: (frame: PhoneFrame) => void) => () => undefined,
	} as unknown as TogetherPhone;

	return {
		phone,
		asked,
		does: (step: object) => {
			const effect: PhoneEffect = { kind: 'step', ...step };

			listeners.forEach((listen) => listen(effect));
		},
	};
}

function companion(
	platform: 'ios' | 'android',
	locale: string,
	phone: TogetherPhone,
): Companion {
	return { platform, locale, phone, plugin: () => 'studio.probe' };
}

test('a step is repeated on the other phones, which say what they could not do', async () => {
	const heard: TogetherNews[] = [];
	const iphone = fakePhone((name) => (name === 'together_compare' ? DIFFERENCE : {}));
	const android = fakePhone((_, { command }) => {
		if (command === 'follow') {
			throw new Error('"Send" is not on this phone\'s screen.');
		}

		return {};
	});
	const german = fakePhone(() => ({}));
	const together = new Together(
		[
			companion('ios', 'en-US', iphone.phone),
			companion('android', 'en-US', android.phone),
			companion('ios', 'de', german.phone),
		],
		(news) => heard.push(news),
	);

	await together.lead();
	iphone.does(STEP);
	await together.settled();

	expect(android.asked).toContainEqual({ command: 'follow', step: STEP, same_language: true });
	expect(german.asked).toContainEqual({ command: 'follow', step: STEP, same_language: false });
	expect(iphone.asked.some(({ command }) => command === 'follow')).toBe(false);
	expect(heard.at(-1)).toEqual({
		missed: { 1: '"Send" is not on this phone\'s screen.' },
		partings: { 'en-US': { step: 'press "Send"', difference: DIFFERENCE } },
	});

	together.stop();
	const before = android.asked.length;

	iphone.does(STEP);
	expect(android.asked).toHaveLength(before);
	expect(android.asked.at(-1)).toEqual({ command: 'lead', on: false });
});

test('a parting names what is missing and the call that was refused', () => {
	expect(describeParting({ step: 'person "share"', difference: DIFFERENCE })).toEqual([
		'Differs since person "share" at message.content:~7: iOS has button "1×", Android has nothing there.',
		'set_audio_rate was answered "true" on iOS and "false" on Android.',
	]);
});
