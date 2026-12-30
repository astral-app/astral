import { expect, test } from 'bun:test';

import { keepSame } from '~/studio/sim/keep-same';

const row = (text: string) => ({ kind: 'text', props: { text }, children: [] as string[] });

test('an equal value is the old object', () => {
	const before = { rows: [row('a'), row('b')], size: [1, 2] };

	expect(keepSame(before, structuredClone(before))).toBe(before);
});

test('a change makes new objects only on the way to it', () => {
	const before = { rows: [row('a'), row('b')], size: [1, 2] };
	const after = keepSame(before, { rows: [row('a'), row('c')], size: [1, 2] });

	expect(after).toEqual({ rows: [row('a'), row('c')], size: [1, 2] });
	expect(after).not.toBe(before);
	expect(after.rows[0]).toBe(before.rows[0]);
	expect(after.rows[1]).not.toBe(before.rows[1]);
	expect(after.size).toBe(before.size);
});

test('rows and fields that came or went are noticed', () => {
	const before = { rows: [row('a'), row('b')] };

	expect(keepSame(before, { rows: [row('a')] })).toEqual({ rows: [row('a')] });
	expect(keepSame<object>({ a: 1, b: 2 }, { a: 1 })).toEqual({ a: 1 });
	expect(keepSame<object>({ a: undefined }, { b: undefined })).toEqual({ b: undefined });
	expect(keepSame(undefined, before)).toBe(before);
});
