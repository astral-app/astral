import { expect, test } from 'bun:test';

import { verdict } from '~/install/app-difference';

const SAME = { changed: [], added: [], missing: [] };

test('an app that was only signed again is the release', () => {
	expect(verdict('0.86.0', SAME)).toMatchObject({
		level: 'good',
		title: 'This is astral 0.86.0, only signed again',
	});
	expect(verdict('0.86.0', { ...SAME, missing: ['PlugIns/Share.appex/Share'] }).level).toBe(
		'good',
	);
});

test('every difference is named', () => {
	expect(
		verdict('0.86.0', {
			changed: [{ file: 'Frameworks/astral.dylib', how: ['its code changed'] }],
			added: ['Frameworks/Extra.dylib'],
			missing: ['Assets.car'],
		}),
	).toEqual({
		level: 'stops',
		title: 'This is not the released astral 0.86.0',
		lines: [
			'Frameworks/astral.dylib: its code changed',
			'Frameworks/Extra.dylib was added',
			'Assets.car is missing',
		],
	});
});

test('a version without a stored recipe stays unknown', () => {
	expect(verdict('0.1.0', undefined).title).toBe('Unknown version');
	expect(verdict(null, SAME).title).toBe('Unknown version');
});
