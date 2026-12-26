import { describe, expect, test } from 'bun:test';

import { Assembler, frames } from '~/studio/phone-channel';

describe('phone channel framing', () => {
	test('large messages split and come back together in any order', () => {
		const payload = Uint8Array.from({ length: 50_000 }, (_, index) => index % 251);
		const parts = frames(7, payload).reverse();
		const assembler = new Assembler();
		let message: { id: number; payload: Uint8Array } | undefined;

		for (const part of parts) {
			message = assembler.push(part) ?? message;
		}

		expect(parts.length).toBeGreaterThan(1);
		expect(message?.id).toBe(7);
		expect(message?.payload).toEqual(payload);
	});

	test('an empty message is one frame', () => {
		expect(new Assembler().push(frames(3, new Uint8Array())[0]!)).toEqual({
			id: 3,
			payload: new Uint8Array(),
		});
	});
});
