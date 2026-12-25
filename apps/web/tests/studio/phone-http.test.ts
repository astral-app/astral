import { afterEach, beforeEach, expect, test } from 'bun:test';

import { decideWith, exchange, exchangeNow, relayAs } from '~/studio/engine/phone-http';
import type { Pluto } from '~/studio/engine/pluto';
import type { Arrived, Failed, Leaving, Next } from '~/studio/engine/rust/phone-requests.gen';

const RELAY = 'https://api.astral.llc/v1/studio/relay';
const PAGE = 'https://site.example/data';
const realFetch = globalThis.fetch;
const signal = new AbortController().signal;

let sent: { url: string; headers: Headers }[] = [];
let asked: { tool: string; input: Leaving | Failed | Arrived }[] = [];
let steps: Next[] = [];
let respond: (url: string) => Response = () => new Response('direct');

function send(relay: string | null): Next {
	return {
		kind: 'send',
		after_ms: 0,
		request: {
			url: relay === null ? PAGE : RELAY,
			method: relay === null ? 'GET' : 'POST',
			headers: [['x-own', '1']],
			sends_body: false,
			timeout_ms: 1000,
			relay,
		},
	};
}

function answer(value: object, first: string | null = null): Next {
	return { kind: 'answer', after_ms: 0, answer: value as never, first_relayed: first };
}

beforeEach(() => {
	sent = [];
	asked = [];
	respond = () => new Response('direct');
	decideWith({
		tool: ((tool: string, input: Leaving) => {
			asked.push({ tool, input });

			return steps.shift();
		}) as unknown as Pluto['tool'],
	});
	globalThis.fetch = (async (url: string, init?: RequestInit) => {
		sent.push({ url, headers: new Headers(init?.headers) });

		return respond(url);
	}) as typeof fetch;
});

afterEach(() => {
	globalThis.fetch = realFetch;
	relayAs(null, () => undefined);
});

test('what a server answers goes to the engine and its answer to the addon', async () => {
	steps = [send(null), answer({ ok: true, body: 'direct' })];

	expect(await exchange({ url: PAGE }, signal)).toEqual({ ok: true, body: 'direct' });
	expect(sent).toHaveLength(1);
	expect(sent[0]!.headers.get('x-own')).toBe('1');
	expect(asked.map(({ tool }) => tool)).toEqual(['net_leave', 'net_arrive']);
	expect(asked[1]!.input).toMatchObject({
		status: 200,
		relayed: false,
		body_base64: btoa('direct'),
	});
});

test('a refused request follows the engine to the relay, which alone gets the session', async () => {
	const hosts: string[] = [];

	relayAs('token', (host) => hosts.push(host));
	respond = (url) => {
		if (url !== RELAY) {
			throw new TypeError('Failed to fetch');
		}

		return new Response('hello', { headers: { 'x-relay-answer': '%7B%7D' } });
	};
	steps = [send(null), send('{"url":"é"}'), answer({ ok: true }, 'site.example')];
	await exchange({ url: PAGE }, signal);

	expect(sent.map(({ url }) => url)).toEqual([PAGE, RELAY]);
	expect(sent[0]!.headers.has('authorization')).toBe(false);
	expect(sent[1]!.headers.get('authorization')).toBe('Bearer token');
	expect(sent[1]!.headers.get('x-relay-request')).toBe(encodeURIComponent('{"url":"é"}'));
	expect(asked[1]).toMatchObject({ tool: 'net_fail', input: { why: 'refused', relayed: false } });
	expect(asked[2]!.input).toMatchObject({ relayed: true, relay_answer: '{}' });
	expect(JSON.stringify(asked)).not.toContain('token');
	expect(hosts).toEqual(['site.example']);
});

test('a streamed answer arrives in pieces', async () => {
	const pieces: string[] = [];

	steps = [send(null), answer({ ok: true, body: '' })];
	await exchange({ url: PAGE }, signal, (piece) => pieces.push(atob(piece)));

	expect(pieces.join('')).toBe('direct');
	expect(asked[1]!.input).toMatchObject({ body_base64: '' });
});

test('a request the engine waits for tells it about a timeout', () => {
	const usual = globalThis.XMLHttpRequest;

	class SilentRequest {
		timeout = 0;
		responseType = '';
		open() {}
		setRequestHeader() {}
		send() {
			expect(this.timeout).toBe(1000);
			throw new DOMException('timed out', 'TimeoutError');
		}
	}

	globalThis.XMLHttpRequest = SilentRequest as never;

	try {
		steps = [send(null), answer({ ok: false })];

		expect(exchangeNow({ url: PAGE })).toEqual({ ok: false });
		expect(asked[0]!.input).toMatchObject({ held: true });
		expect(asked[1]).toMatchObject({ tool: 'net_fail', input: { why: 'timeout' } });
	} finally {
		globalThis.XMLHttpRequest = usual;
	}
});
