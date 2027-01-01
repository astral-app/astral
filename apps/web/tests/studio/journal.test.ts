import { describe, expect, test } from 'bun:test';

import {
	type Moment,
	causeText,
	joinMoments,
	refreshAdvice,
	shortValue,
	stepBar,
	stepTime,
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

	test('draws a step between the first and the last one', () => {
		const step = (at_ms: number | null, took_ms: number) => ({
			depth: 1,
			kind: 'call',
			text: 'http.get()',
			at_ms,
			took_ms,
		});
		const steps = [step(0, 50), step(50, 150), step(null, 0)];

		expect(stepBar(steps, steps[1])).toEqual({ left: '25%', width: '75%' });
		expect(stepBar(steps, steps[2])).toBeUndefined();
		expect(stepTime(steps[1])).toBe('+50 ms for 150 ms');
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
