import { describe, expect, test } from 'bun:test';

import type { ActivityEntry } from '~/studio/activity';
import {
	type Moment,
	causeText,
	joinMoments,
	momentLines,
	refreshAdvice,
	shortValue,
} from '~/studio/journal';

function moment(id: number, activity = 0): Moment {
	return { id, at: 0, cause: { kind: 'back' }, told: [], activity, route: 'chat', changed: 0 };
}

describe('journal', () => {
	test('names what happened', () => {
		expect(causeText({ kind: 'type', label: 'composer', text: 'hi' })).toBe(
			'Typed “hi” into composer',
		);
		expect(causeText({ kind: 'unknown' })).toBe('unknown');
	});

	test('replaces the moments that grew', () => {
		const grown = { ...moment(2), changed: 4 };

		expect(joinMoments([moment(1), moment(2)], [grown, moment(3)])).toEqual([
			moment(1),
			grown,
			moment(3),
		]);
	});

	test('puts what the addon did in the moment it did it', () => {
		const log = (id: number): ActivityEntry => ({
			id,
			run: 0,
			plugin: 'studio.probe',
			at: 0,
			kind: 'log',
			text: `line ${id}`,
		});
		const told = { ...moment(1, 4), told: [{ kind: 'unsimulated', name: 'Gift' }] };

		expect(momentLines(told, moment(2, 6), [log(4), log(5), log(6), log(7)])).toEqual([
			{ kind: 'log', text: 'line 5' },
			{ kind: 'log', text: 'line 6' },
			{ kind: 'phone', text: 'unsimulated: Gift' },
		]);
	});

	test('shortens long values', () => {
		expect(shortValue(null)).toBe('nothing');
		expect(shortValue('x'.repeat(100))).toHaveLength(61);
	});
});

test('a full refresh says which smaller one would have done', () => {
	const refreshed = { asked: 85, changed: 1, named: ['send'], smaller: null };

	expect(refreshAdvice(refreshed)).toEqual({
		text: 'A full refresh asked 85 parts of the screen again and 1 changed: send.',
		call: null,
	});
	expect(
		refreshAdvice({ ...refreshed, smaller: { kind: 'element', value: 'send', asked: 1 } }).call,
	).toBe('astral.ui.refresh({ element = "send" })');
});
