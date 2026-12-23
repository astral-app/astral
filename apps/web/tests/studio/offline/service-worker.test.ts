import { beforeAll, beforeEach, expect, test } from 'bun:test';

type Fired = {
	waitUntil(promise: Promise<unknown>): void;
	data?: { kind: string };
	ports?: { postMessage(value: unknown): void }[];
};
type Listener = (event: Fired) => void;

const ORIGIN = 'https://astral.test';
const PAGES = ['/studio', '/studio/phone'];
const CORE = ['/assets/preview-new.wasm', '/assets/flow-new.bin'];
const EXTRA = ['/assets/sheets-new.bin', '/discord-strings/fr.bin'];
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

	return url.startsWith('/studio-offline.json')
		? Response.json({ core: CORE, extra: EXTRA })
		: new Response(url);
}

async function fire(type: string, message: Omit<Fired, 'waitUntil'> = {}) {
	const work: Promise<unknown>[] = [];

	listeners.get(type)?.({ ...message, waitUntil: (promise) => work.push(promise) });
	await Promise.all(work);
}

async function askForEverything(): Promise<unknown> {
	const answers: unknown[] = [];

	await fire('message', {
		data: { kind: 'keep-everything' },
		ports: [{ postMessage: (value) => answers.push(value) }],
	});

	return answers[0];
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

	expect(storedPaths()).toEqual(expect.arrayContaining([...PAGES, ...OLD_BUILD, ...CORE]));
	expect(storedPaths().filter((path) => EXTRA.includes(path))).toEqual([]);
});

test('activating deletes only what the new build replaced', async () => {
	stored.set(absolute('/assets/sheets-new.bin'), new Response('opened before'));
	await fire('install');
	await fire('activate');

	const paths = storedPaths();

	expect(paths).toEqual(expect.arrayContaining([...PAGES, ...CORE, '/assets/sheets-new.bin']));
	expect(paths.filter((path) => OLD_BUILD.includes(path))).toEqual([]);
});

test('activating without the new list deletes nothing', async () => {
	online = false;
	await fire('install');
	await fire('activate');

	expect(storedPaths()).toEqual([...PAGES, ...OLD_BUILD]);
});

test('asking for everything keeps the rare files, in this build and the next', async () => {
	expect(await askForEverything()).toBe(true);
	expect(storedPaths()).toEqual(expect.arrayContaining([...CORE, ...EXTRA]));

	for (const path of [...CORE, ...EXTRA]) {
		stored.delete(absolute(path));
	}

	await fire('install');

	expect(storedPaths()).toEqual(expect.arrayContaining([...CORE, ...EXTRA]));
});

test('asking for everything without a network reports that it is not kept', async () => {
	online = false;

	expect(await askForEverything()).toBe(false);
});
