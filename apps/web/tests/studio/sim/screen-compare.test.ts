import { expect, test } from 'bun:test';

import type { JsonValue } from '~/json';
import { compareScreens, differenceCount } from '~/studio/sim/screen-compare';

const phone: JsonValue = {
	id: 1,
	children: [
		{ id: 2, identifier: 'astral.row.open-settings', label: 'Open settings', children: [] },
		{ id: 3, identifier: 'send-button', text: 'Send', children: [] },
		{ id: 4, text: 'Welcome back', children: [] },
	],
};

const simulated: JsonValue = {
	id: 1,
	kind: 'view',
	props: {},
	children: [
		{
			id: 2,
			kind: 'view',
			props: {
				accessibilityId: 'astral.row.open-settings',
				accessibilityLabel: 'Open settings',
			},
			children: [],
		},
		{
			id: 3,
			kind: 'view',
			props: { accessibilityId: 'send-button', spans: [{ text: 'Post' }] },
			children: [],
		},
		{ id: 5, kind: 'view', props: { accessibilityId: 'gift-button' }, children: [] },
		{ id: 6, kind: 'text', props: { spans: [{ text: 'Welcome back' }] }, children: [] },
	],
};

test('reads both trees alike and lists what differs', () => {
	const comparison = compareScreens(phone, simulated);

	expect(comparison.changedText).toEqual([
		{ identifier: 'send-button', phone: 'Send', simulated: 'Post' },
	]);
	expect(comparison.onlyInSimulator).toEqual([{ identifier: 'gift-button', text: '' }]);
	expect(comparison.onlyOnPhone).toEqual([]);
	expect(comparison.textOnlyOnPhone).toEqual([]);
	expect(differenceCount(comparison)).toBe(2);
});

test('finds no differences between a screen and itself', () => {
	expect(differenceCount(compareScreens(simulated, simulated))).toBe(0);
});
