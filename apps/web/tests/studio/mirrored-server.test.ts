import { afterEach, beforeEach, expect, test } from 'bun:test';

import { mirroredServer } from '~/studio/mirrored-server';

const realFetch = globalThis.fetch;
const realCaches = globalThis.caches;
let kept: Response | undefined;

beforeEach(() => {
	kept = undefined;
	globalThis.caches = {
		open: async () => ({
			put: async (_url: string, response: Response) => {
				kept = response;
			},
			match: async () => kept?.clone(),
		}),
	} as unknown as CacheStorage;
});

afterEach(() => {
	globalThis.fetch = realFetch;
	globalThis.caches = realCaches;
});

function answer(reply: () => Promise<Response>) {
	globalThis.fetch = reply as unknown as typeof fetch;
}

test('a failed or slow answer shows the server from last time', async () => {
	answer(async () => Response.json({ name: 'astral' }));
	expect(await mirroredServer()).toEqual({ name: 'astral' });

	answer(async () => new Response('', { status: 503 }));
	expect(await mirroredServer()).toEqual({ name: 'astral' });

	answer(() => new Promise(() => undefined));
	expect(await mirroredServer(5)).toEqual({ name: 'astral' });

	answer(async () => Response.json({ name: 'newer' }));
	expect(await mirroredServer()).toEqual({ name: 'newer' });
});

test('a browser that never got the server uses the sample one', async () => {
	answer(async () => {
		throw new Error('offline');
	});

	expect(await mirroredServer()).toBeNull();
});
