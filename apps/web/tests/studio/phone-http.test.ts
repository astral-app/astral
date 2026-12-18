import { afterEach, beforeEach, expect, test } from 'bun:test';

import { exchange, exchangeNow, relayAs, shapeAnswersWith } from '~/studio/engine/phone-http';
import type { JsonObject } from '~/server/sync';

const RELAY = 'https://api.astral.llc/v1/studio/relay';
const realFetch = globalThis.fetch;
const signal = new AbortController().signal;

let sent: { url: string; asked: Record<string, unknown> | null }[] = [];
let relayedHosts: string[] = [];
let allowsPages = false;

function shapedAsCore(answer: JsonObject): JsonObject {
	const { error, body_base64: body, ...rest } = answer;
	const status = Number(rest.status ?? 0);

	return error
		? { ...rest, status: 0, ok: false, headers: {}, body: '', error }
		: { ...rest, ok: status >= 200 && status < 300, body: atob(String(body ?? '')) };
}

function answered(): Response {
	const answer = { status: 200, url: 'https://final.example/', headers: { 'x-kind': 'relayed' } };

	return new Response('hello', {
		headers: { 'x-relay-answer': encodeURIComponent(JSON.stringify(answer)) },
	});
}

beforeEach(() => {
	shapeAnswersWith(shapedAsCore);
	sent = [];
	relayedHosts = [];
	allowsPages = false;
	globalThis.fetch = (async (url: string, init?: RequestInit) => {
		const asked = new Headers(init?.headers).get('x-relay-request');

		sent.push({ url, asked: asked ? JSON.parse(decodeURIComponent(asked)) : null });

		if (url === RELAY) {
			return answered();
		}

		if (!allowsPages) {
			throw new TypeError('Failed to fetch');
		}

		return new Response('direct');
	}) as typeof fetch;
});

afterEach(() => {
	globalThis.fetch = realFetch;
	relayAs(null, () => undefined);
});

test('a blocked read goes through the relay once signed in', async () => {
	const options = { url: 'https://closed.example/data' };
	const blocked = (await exchange(options, signal)) as { error: string };

	expect(blocked.error).toContain('CORS');

	relayAs('token', (host) => relayedHosts.push(host));

	const reply = await exchange(options, signal);

	expect(reply).toMatchObject({ status: 200, ok: true, body: 'hello' });
	expect(relayedHosts).toEqual(['closed.example']);

	sent = [];
	await exchange(options, signal);
	expect(sent.map(({ url }) => url)).toEqual([RELAY]);
	expect(relayedHosts).toHaveLength(1);
});

test('a write is never sent twice', async () => {
	relayAs('token', () => undefined);
	await exchange({ url: 'https://writes.example/', method: 'post', body: 'x' }, signal);

	expect(sent).toHaveLength(1);
	expect(sent[0]).toMatchObject({ url: RELAY, asked: { method: 'POST' } });
});

test('a server that allows pages is asked directly', async () => {
	allowsPages = true;
	relayAs('token', () => undefined);
	await exchange({ url: 'https://open.example/' }, signal);
	await exchange({ url: 'https://open.example/', method: 'POST' }, signal);

	expect(sent.map(({ url }) => url)).toEqual(['https://open.example/', 'https://open.example/']);
});

test('headers only a device can send take the relay', async () => {
	allowsPages = true;
	relayAs('token', () => undefined);
	await exchange({ url: 'https://agent.example/', headers: { 'User-Agent': 'mine' } }, signal);

	expect(sent[0]).toMatchObject({ url: RELAY, asked: { headers: { 'User-Agent': 'mine' } } });
});

test('a site that never answers holds the phone up only once', () => {
	const usual = globalThis.XMLHttpRequest;
	let tries = 0;

	class SilentRequest {
		timeout = 0;
		responseType = '';
		open() {}
		setRequestHeader() {}
		send() {
			tries += 1;
			expect(this.timeout).toBeGreaterThan(0);
			throw new DOMException('timed out', 'TimeoutError');
		}
	}

	globalThis.XMLHttpRequest = SilentRequest as never;

	try {
		const url = 'https://silent.example/catalog';

		expect(exchangeNow({ url })).toMatchObject({ ok: false });
		expect(exchangeNow({ url })).toMatchObject({ ok: false });
		expect(tries).toBe(1);
	} finally {
		globalThis.XMLHttpRequest = usual;
	}
});
