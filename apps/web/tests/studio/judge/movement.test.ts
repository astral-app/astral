import { expect, test } from 'bun:test';

import { movementVerdicts } from '~/studio/judge/movement';
import { lineOfByte } from '~/studio/judge/source-place';

const SOURCE = 'local text = "é"\nastral.ui.insert("message-row", { type = "view" })\n';

const slid = {
	nodes: [1_000_000_001, 1_000_000_002],
	addon: 'studio.badge',
	call: 'astral.ui.insert',
	offset: new TextEncoder().encode(SOURCE).lastIndexOf('{'.charCodeAt(0)),
	ways: ['slides' as const],
	steps: 40,
	lasted_ms: 5900,
};

test('a byte after a letter of two bytes is on the right line', () => {
	expect(lineOfByte(SOURCE, slid.offset)).toBe(2);
});

test('what moves with less motion is a mistake with a way out', () => {
	const [verdict, ...others] = movementVerdicts(
		{ reduced: true, found: [slid, { ...slid, addon: 'astral.other' }] },
		SOURCE,
		'studio.badge',
		[{ line: 4, source: 'guarded' }],
	);

	expect(others).toEqual([]);
	expect(verdict?.title).toBe('This slides although the person asked for less motion');
	expect(verdict?.line).toBe(2);
	expect(verdict?.soft).toBe(false);
	expect(verdict?.remedies?.[0]?.source).toBe('guarded');
});

test('what moves for long with full motion is only a note', () => {
	const [verdict] = movementVerdicts(
		{
			reduced: false,
			found: [{ ...slid, offset: null, call: 'astral.ui.animate studio.badge:7' }],
		},
		SOURCE,
		'studio.badge',
		[{ line: 4, source: 'guarded' }],
	);

	expect(verdict?.soft).toBe(true);
	expect(verdict?.line).toBe(7);
	expect(verdict?.remedies).toEqual([]);
});
