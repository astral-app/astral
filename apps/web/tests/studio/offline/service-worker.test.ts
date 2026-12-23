import { beforeAll, beforeEach, expect, test } from 'bun:test';

type Listener = (event: { waitUntil(promise: Promise<unknown>): void }) => void;

const ORIGIN = 'https://astral.test';
const PAGES = ['/studio', '/studio/phone'];
const NEW_BUILD = ['/assets/preview-new.wasm', '/assets/flow-new.bin', '/discord-fonts/sans.woff2'];
const OLD_BUILD = [
	'/assets/preview-old.wasm',
	'/screens/flow.bin',
	'/studio/preview.wasm',
	'/studio/discord-icons.pack',
	'/studio-offline.json?build=old',
];

const listeners = new Map<string, Listener>();
let stored = new Map<string, Response>();
let online = true;

function absolute(request: Request | string): string {
	return new URL(typeof request === 'string' ? request : request.url, ORIGIN).href;
}

const cache = {
	match: async (request: Request | string) => stored.get(absolute(request))?.clone(),
	put: async (request: Request | string, response: Response) => {
		stored.set(absolute(request), response);
	},
	add: async (url: string) => {
		stored.set(absolute(url), await answer(url));
	},
	delete: async (request: Request | string) => stored.delete(absolute(request)),
	keys: async () => [...stored.keys()].map((url) => new Request(url)),
};

async function answer(url: string): Promise<Response> {
	if (!online) {
		throw new TypeError('offline');
	}

	return url.startsWith('/studio-offline.json') ? Response.json(NEW_BUILD) : new Response(url);
}

async function fire(type: string) {
	const work: Promise<unknown>[] = [];

	listeners.get(type)?.({ waitUntil: (promise) => work.push(promise) });
	await Promise.all(work);
}

function storedPaths(): string[] {
	return [...stored.keys()].map((url) => url.slice(ORIGIN.length));
}

beforeAll(async () => {
	const scope = {
		addEventListener: (type: string, listener: Listener) => listeners.set(type, listener),
		caches: { open: async () => cache, match: cache.match },
		clients: { claim: async () => undefined },
		fetch: answer,
	};

	Object.assign(globalThis, scope);
	await import('~/studio/offline/service-worker');
});

beforeEach(() => {
	online = true;
	stored = new Map([...PAGES, ...OLD_BUILD].map((path) => [absolute(path), new Response(path)]));
});

test('installing keeps the old build for the pages still open on it', async () => {
	await fire('install');

	expect(storedPaths()).toEqual(expect.arrayContaining([...PAGES, ...OLD_BUILD, ...NEW_BUILD]));
});

test('activating deletes only what the new build replaced', async () => {
	await fire('install');
	await fire('activate');

	const paths = storedPaths();

	expect(paths).toEqual(expect.arrayContaining([...PAGES, ...NEW_BUILD]));
	expect(paths.filter((path) => OLD_BUILD.includes(path))).toEqual([]);
});

test('activating without the new list deletes nothing', async () => {
	online = false;
	await fire('install');
	await fire('activate');

	expect(storedPaths()).toEqual([...PAGES, ...OLD_BUILD]);
});
