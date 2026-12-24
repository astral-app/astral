import { afterEach, expect, test } from 'bun:test';

import { sendToPhone } from '~/account/phone-installs';

const realFetch = globalThis.fetch;
const addon = { id: 'astral.solar', kind: 'plugin' } as const;

/** Answers every request the same way, and keeps the requests. */
function answerWith(status: number, body: object): Request[] {
	const requests: Request[] = [];

	globalThis.fetch = (async (url: string, options: RequestInit) => {
		requests.push(new Request(url, options));
		return Response.json(body, { status });
	}) as unknown as typeof fetch;

	return requests;
}

afterEach(() => {
	globalThis.fetch = realFetch;
});

test('an addon is sent with the account session', async () => {
	const requests = answerWith(200, { sent: true });

	expect(await sendToPhone(addon, 'secret')).toBe('sent');
	expect(requests[0]!.url).toBe('https://api.astral.llc/v1/account/installs');
	expect(requests[0]!.headers.get('authorization')).toBe('Bearer secret');
	expect(await requests[0]!.json()).toEqual({ kind: 'plugin', id: 'astral.solar' });
});

test('an ended session asks for a new sign-in', async () => {
	answerWith(401, { code: 'unauthorized', message: 'Sign in with Discord first.' });

	expect(await sendToPhone(addon, 'old')).toBe('signed-out');
});

test('a refusal says why', async () => {
	answerWith(409, { code: 'no_phone', message: 'No phone is signed in with this account.' });

	expect(await sendToPhone(addon, 'secret')).toEqual({
		failed: 'No phone is signed in with this account.',
	});
});
