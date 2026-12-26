import { afterAll, beforeAll, beforeEach, expect, mock, test } from 'bun:test';

import type { JsonObject } from '~/json';
import { connectAs } from '~/studio/engine/phone-http';

type Message = JsonObject & { id?: number; event?: string; error?: string };

const SCREEN = '/screens/flow.bin';
const ADDRESS = 'https://author.example/';
const OFFLINE = 'The Internet connection appears to be offline.';
const real = {
	fetch: globalThis.fetch,
	XMLHttpRequest: globalThis.XMLHttpRequest,
	WebSocket: globalThis.WebSocket,
	postMessage: globalThis.postMessage,
	addEventListener: globalThis.addEventListener,
	OffscreenCanvas: globalThis.OffscreenCanvas,
};

let connections: string[] = [];
let queued: JsonObject[] = [];
let answers: JsonObject[] = [];
let started: JsonObject = {};
let heldAnswer: JsonObject | undefined;
let listen: (event: { data: unknown }) => void = () => undefined;
const waiting = new Map<number, (message: Message) => void>();

class OpenSocket extends EventTarget {
	static OPEN = 1;
	static opened: OpenSocket[] = [];
	readyState = 1;
	binaryType = '';
	closed = false;

	constructor(url: string) {
		super();
		connections.push(url);
		OpenSocket.opened.push(this);
	}

	send() {}

	close() {
		this.closed = true;
	}
}

class RealRequest {
	open(_method: string, url: string) {
		connections.push(url);
	}
	setRequestHeader() {}
	send() {
		throw new DOMException('refused', 'NetworkError');
	}
}

function answered(url: string, error: string): JsonObject {
	return { kind: 'answer', after_ms: 0, answer: { url, error }, first_relayed: null };
}

function leave({ network, options }: JsonObject): JsonObject {
	const url = (options as JsonObject).url as string;

	return network === 'offline'
		? answered(url, OFFLINE)
		: {
				kind: 'send',
				after_ms: 0,
				request: {
					url,
					method: 'GET',
					headers: [],
					sends_body: false,
					timeout_ms: 1000,
					relay: null,
				},
			};
}

function engine(ask: (question: JsonObject) => JsonObject) {
	return {
		loadScreen: () => null,
		capture: () => ({ memory: new Uint8Array(), fds: [] }),
		tool(name: string, input: JsonObject) {
			switch (name) {
				case 'phone_start':
					started = input;
					queued = [
						{ kind: 'socket', request: 1, url: 'wss://author.example/live' },
						{ kind: 'http', request: 2, options: { url: ADDRESS } },
					];
					heldAnswer = ask({ kind: 'http', options: { url: `${ADDRESS}held` } });

					return [];
				case 'phone_turn':
					return {
						requests: queued.splice(0),
						effects: [],
						pictures: [],
						shows: false,
						wake_ms: null,
						save_ms: null,
					};
				case 'phone_saving':
					return input;
				case 'phone_complete':
					answers.push(input);

					return null;
				case 'net_leave':
					return leave(input);
				case 'net_fail':
					return answered(
						((input.leaving as JsonObject).options as JsonObject).url as string,
						input.why === 'lost' ? OFFLINE : String(input.why),
					);
				default:
					return null;
			}
		},
	};
}

beforeAll(async () => {
	mock.module('~/studio/engine/screens', () => ({
		SCREEN_URLS: { flow: SCREEN },
		screenUrl: () => SCREEN,
	}));
	mock.module('~/studio/engine/pluto', () => ({
		createPluto: async (
			_module: unknown,
			_line: unknown,
			_files: unknown,
			ask: (question: JsonObject) => JsonObject,
		) => engine(ask),
	}));

	Object.assign(globalThis, {
		OffscreenCanvas: class {
			getContext() {
				return null;
			}
		},
		XMLHttpRequest: RealRequest,
		WebSocket: OpenSocket,
		fetch: async (url: string, init?: RequestInit) => {
			if (url === SCREEN) {
				return new Response(new Uint8Array(1));
			}

			connections.push(url);

			return new Promise((_resolve, reject) => {
				init?.signal?.addEventListener('abort', () => reject(new Error('aborted')));
			});
		},
		addEventListener: (_kind: string, listener: typeof listen) => {
			listen = listener;
		},
		postMessage: (message: Message) => {
			if (message.id !== undefined) {
				waiting.get(message.id)?.(message);
			}
		},
	});

	await import('~/studio/engine/phone-worker');
});

let lastId = 0;

function ask(request: object): Promise<Message> {
	const id = ++lastId;

	return new Promise((resolve) => {
		waiting.set(id, resolve);
		listen({ data: { ...request, id } });
	});
}

async function boot(start: object) {
	const boot = { engine: { module: {}, identity: 'test' }, files: [], setup: {}, ...start };

	expect(
		await ask({ kind: 'boot', boot: { style: {}, session: null, ...boot } }),
	).not.toHaveProperty('error');
	await settle();
}

async function settle() {
	await Bun.sleep(20);
}

beforeEach(() => {
	connections = [];
	answers = [];
	OpenSocket.opened = [];
});

afterAll(() => {
	Object.assign(globalThis, real);
	connectAs('online');
	mock.restore();
});

function expectOffline() {
	expect(answers).toContainEqual({
		kind: 'socket',
		request: 1,
		happened: { event: 'error', data: OFFLINE },
		finished: true,
	});
	expect(answers).toContainEqual({
		kind: 'http',
		request: 2,
		response: { url: ADDRESS, error: OFFLINE },
	});
}

test.each([
	['set to Offline', { network: 'offline' }, 'offline'],
	['standing in for another', { standsIn: true, network: 'online' }, 'online'],
	['an addon is tried on', { isolated: true }, 'online'],
])('a phone %s opens nothing while an addon starts', async (_name, start, discord) => {
	await boot(start);

	expect(connections).toEqual([]);
	expect(started.network).toBe(discord);
	expect(heldAnswer).toMatchObject({ error: OFFLINE });
	expectOffline();
});

test('a hidden phone stays without a connection when its conditions change', async () => {
	await boot({ isolated: true });
	queued = [{ kind: 'socket', request: 3, url: 'wss://author.example/again' }];
	await ask({ kind: 'network', profile: 'lte' });
	await settle();

	expect(connections).toEqual([]);
});

test('going offline ends what is open, and nothing new opens', async () => {
	await boot({ network: 'online' });

	expect(connections).toContain('wss://author.example/live');
	expect(connections).toContain(ADDRESS);

	connections = [];
	await ask({ kind: 'network', profile: 'offline' });
	queued = [{ kind: 'socket', request: 3, url: 'wss://author.example/again' }];
	await ask({ kind: 'network', profile: 'offline' });
	await settle();

	expect(OpenSocket.opened.map(({ closed }) => closed)).toEqual([true]);
	expect(connections).toEqual([]);
	expectOffline();
	expect(answers.filter(({ request }) => request === 1)).toHaveLength(1);
	expect(answers).toContainEqual(expect.objectContaining({ request: 3, finished: true }));
});
