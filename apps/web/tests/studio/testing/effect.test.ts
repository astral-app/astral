import { expect, test } from 'bun:test';

import { describeContrast, findEffect, playEffect } from '~/studio/testing/effect';

const PLUGIN = 'studio.badge';
const APPEARS = {
	kind: 'screen' as const,
	element: 'message-row',
	property: null,
	without: 'nothing',
	with: 'New member',
	offset: null,
};
const EFFECT = {
	attempt: { seed: 0, deeds: [{ kind: 'say' as const, text: 'hi' }] },
	contrasts: [APPEARS],
	place: { channel: '1', guild: '2', last_message: null, user: '3' },
};
const HERE = { seed: 0, deeds: [{ kind: 'say' as const, text: 'hi here' }] };

type Input = { command: string; deed?: object };

function phoneThat(answers: (input: Input) => unknown) {
	const asked: string[] = [];

	return {
		asked,
		tool: (async (_name: string, input: Input) => {
			asked.push(input.command);

			return answers(input);
		}) as never,
	};
}

test('a difference is told in the words of the screen', () => {
	expect(describeContrast(APPEARS)).toBe('“New member” appears');
	expect(describeContrast({ ...APPEARS, without: 'Bot', with: 'nothing' })).toBe('“Bot” is gone');
	expect(
		describeContrast({ ...APPEARS, property: 'spans', without: '#ff8800', with: '#ff8800' }),
	).toBe('“#ff8800” looks different');
	expect(describeContrast({ ...APPEARS, property: 'radius', without: '16', with: '4' })).toBe(
		'The radius of message-row is 4 instead of 16',
	);
	expect(
		describeContrast({
			kind: 'felt',
			without: [],
			with: ['{"kind":"haptic"}', '{"kind":"haptic"}'],
		}),
	).toBe('Only with the addon: haptic');
	expect(describeContrast({ kind: 'sent', without: ['POST /a {}'], with: [] })).toBe(
		'Only without the addon: POST /a {}',
	);
});

test('the search ends with what it found', async () => {
	const phone = phoneThat(({ command }) =>
		command === 'try'
			? { tries: 0, found: null, done: false }
			: { tries: 3, found: EFFECT, done: true },
	);
	const seen: number[] = [];
	const { found } = await findEffect(phone, PLUGIN, 1, ({ tries }) => {
		seen.push(tries);

		return true;
	});

	expect(found).toEqual(EFFECT);
	expect(seen).toEqual([0, 3]);
	expect(phone.asked).toEqual(['try', 'go_on']);
});

test('the steps are done one at a time, as the open phone can do them', async () => {
	const done: unknown[] = [];
	const phone = phoneThat(({ command, deed }) => {
		if (command === 'act') {
			done.push(deed);
		}

		return command === 'prepare' ? HERE : command === 'outline' ? [7] : null;
	});

	expect(await playEffect(phone, PLUGIN, EFFECT, () => true)).toEqual([7]);
	expect(phone.asked).toEqual(['prepare', 'act', 'finish', 'outline']);
	expect(done).toEqual(HERE.deeds);

	phone.asked.length = 0;

	expect(await playEffect(phone, PLUGIN, EFFECT, () => false)).toEqual([]);
	expect(phone.asked).toEqual(['prepare', 'finish']);
});
