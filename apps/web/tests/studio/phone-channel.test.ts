import { describe, expect, test } from 'bun:test';

import { Assembler, frames, jobFor } from '~/studio/phone-channel';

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

describe('bridge requests as phone jobs', () => {
	test('push and eval take the shapes the phone expects', () => {
		expect(jobFor('/push', 'POST', JSON.stringify({ manifest: 'm', main: 'x' }))).toEqual({
			method: 'PUT',
			route: '/plugin',
			body: JSON.stringify({ manifest: 'm', main: 'x', modules: {}, assets: {} }),
		});
		expect(
			jobFor(
				'/push',
				'POST',
				JSON.stringify({ manifest: 'm', main: 'x', modules: { 'a.lua': 'return 1' } }),
			)?.body,
		).toContain('"modules":{"a.lua":"return 1"}');
		expect(jobFor('/at', 'POST', JSON.stringify({ x: 0.5, y: 0.25 }))).toEqual({
			method: 'POST',
			route: '/at',
			body: JSON.stringify({ x: 0.5, y: 0.25 }),
		});
		expect(jobFor('/tap', 'POST', JSON.stringify({ x: 0.1, y: 0.2 }))).toEqual({
			method: 'POST',
			route: '/tap',
			body: JSON.stringify({ x: 0.1, y: 0.2 }),
		});
		expect(jobFor('/type', 'POST', JSON.stringify({ text: 'hi' }))).toEqual({
			method: 'POST',
			route: '/type',
			body: JSON.stringify({ text: 'hi' }),
		});
		expect(jobFor('/tree', 'POST', '{}')).toEqual({
			method: 'POST',
			route: '/tree',
			body: '{}',
		});
		expect(jobFor('/eval', 'POST', JSON.stringify({ plugin: 'p', code: 'return 1' }))).toEqual({
			method: 'POST',
			route: '/eval',
			body: JSON.stringify({ plugin: 'p', code: 'return 1', shapes: true }),
		});
	});

	test('logs, presses and screenshots carry their query', () => {
		expect(jobFor('/logs?since=4', 'GET', '')).toEqual({
			method: 'GET',
			route: '/logs',
			query: { since: '4' },
		});
		expect(jobFor('/presses?after=9', 'GET', '')).toEqual({
			method: 'POST',
			route: '/presses',
			body: JSON.stringify({ after: 9 }),
		});
		expect(jobFor('/screenshot', 'GET', '')).toEqual({ method: 'GET', route: '/screenshot' });
		expect(jobFor('/webtransport', 'GET', '')).toBeUndefined();
	});
	test("turns a recording switch into the phone's gateway recording route", () => {
		expect(jobFor('/gateway/record', 'POST', '{"on":true}')).toEqual({
			method: 'POST',
			route: '/gateway/record',
			body: '{"on":true}',
		});
		expect(jobFor('/gateway/record', 'POST', '{"on":"yes"}')?.body).toBe('{"on":false}');
	});
});
