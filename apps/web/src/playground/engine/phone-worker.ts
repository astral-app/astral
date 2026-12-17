import { Directory, File } from '@bjorn3/browser_wasi_shim';

import type { JsonObject, JsonValue } from '~/server/sync';

import {
	connectAs,
	exchange,
	exchangeNow,
	type HttpOptions,
	type PhoneNetwork,
} from './phone-http';
import { createPluto, type Pluto } from './pluto';
import { measureWidth } from './phone-ruler';

export type PhoneFile = { name: string; text?: string; bytes?: Uint8Array };

export type PhoneBoot = {
	engine: string;
	screens: string;
	files: PhoneFile[];
	setup: JsonObject;
	style: JsonObject;
	opened?: Uint8Array;
};

export type PhoneRequest =
	| { id: number; kind: 'boot'; boot: PhoneBoot }
	| { id: number; kind: 'tool'; name: string; input: JsonValue }
	| { id: number; kind: 'screen'; name: string; bytes: Uint8Array }
	| { kind: 'drawn' };

export type PhoneFrame = {
	tree: JsonValue;
	page: number;
	depth: number;
	route: string;
	motion: 'push' | 'sheet' | null;
	taps: number[];
	holds: number[];
};

export type PhonePicture = { path: string; data: Blob };

export type PhoneEffect = JsonObject & { kind: string };

export type PhoneMessage =
	| { id: number; value: JsonValue }
	| { id: number; error: string }
	| { event: 'frames'; frames: PhoneFrame[] }
	| { event: 'effects'; effects: PhoneEffect[] }
	| { event: 'files'; files: PhonePicture[] }
	| { event: 'line'; line: string }
	| { event: 'stopped'; reason: string };

type Ticked = { frames: PhoneFrame[]; effects: PhoneEffect[]; next: number | null };

const SETTINGS = '[astral]\ndeveloper-mode = true\n';
const ROOT = 'phone';
const FIRST_SCREEN = 'flow';
const MOVING_MS = 8;
const FILE_SCHEME = 'phone:';
const LONGEST_SLEEP_MS = 60_000;

const files = new Directory(new Map());
const encoder = new TextEncoder();
const sent = new Map<string, Uint8Array>();
const running = new Map<number, AbortController>();
const fetched = new Map<string, Promise<void>>();
let engine: Pluto | undefined;
let screens = '';
let alarm: ReturnType<typeof setTimeout> | undefined;
let kept: PhoneFrame[] = [];
let drawing = false;

function post(message: PhoneMessage) {
	self.postMessage(message);
}

function folder(parent: Directory, name: string): Directory {
	const existing = parent.contents.get(name);

	if (existing instanceof Directory) {
		return existing;
	}

	const created = new Directory(new Map());

	parent.contents.set(name, created);

	return created;
}

function write(path: string, data: Uint8Array) {
	const parts = path.split('/').filter(Boolean);
	const name = parts.pop();

	if (name) {
		parts.reduce(folder, files).contents.set(name, new File(data));
	}
}

function phone(): Pluto {
	if (!engine) {
		throw new Error('The phone is off.');
	}

	return engine;
}

function now(): number {
	return performance.timeOrigin + performance.now();
}

function run<T>(name: string, input: JsonValue): T {
	return phone().tool<T>(name, JSON.stringify(input));
}

function answer(question: JsonValue): JsonValue {
	const asked = question as JsonObject;

	switch (asked.kind) {
		case 'measure':
			return measureWidth(String(asked.text), Number(asked.size), Number(asked.weight));
		case 'http':
			return exchangeNow(asked.options as HttpOptions);
		default:
			return null;
	}
}

function read(path: string): Uint8Array | undefined {
	let held: Directory | File | undefined = files;

	for (const part of path.split('/').filter(Boolean)) {
		const next: unknown = held instanceof Directory ? held.contents.get(part) : undefined;

		held = next instanceof Directory || next instanceof File ? next : undefined;
	}

	return held instanceof File ? held.data : undefined;
}

function pathsIn(value: JsonValue, found: Set<string>) {
	if (typeof value === 'string') {
		if (value.startsWith(FILE_SCHEME)) {
			found.add(value.slice(FILE_SCHEME.length));
		}
	} else if (value && typeof value === 'object') {
		for (const inner of Object.values(value)) {
			pathsIn(inner, found);
		}
	}
}

function sendPictures(frames: PhoneFrame[]) {
	const paths = new Set<string>();

	frames.forEach((frame) => pathsIn(frame.tree, paths));

	const fresh = [...paths].flatMap((path) => {
		const data = read(path);

		if (!data || sent.get(path) === data) {
			return [];
		}

		sent.set(path, data);

		return [{ path, data: new Blob([data.slice()]) }];
	});

	if (fresh.length > 0) {
		post({ event: 'files', files: fresh });
	}
}

function keep(frames: PhoneFrame[]) {
	for (const frame of frames) {
		if (kept.at(-1)?.page === frame.page) {
			kept.pop();
		}

		kept.push(frame);
	}
}

function show() {
	if (drawing || kept.length === 0) {
		return;
	}

	const frames = kept;

	kept = [];
	drawing = true;
	sendPictures(frames);
	post({ event: 'frames', frames });
}

function request(effect: PhoneEffect) {
	const id = Number(effect.request);
	const control = new AbortController();

	running.set(id, control);

	const streamed =
		effect.streamed === true
			? (data: string) => {
					run('phone_complete', { kind: 'chunk', request: id, data });
					tick();
				}
			: undefined;

	void exchange(effect.options as HttpOptions, control.signal, streamed).then((response) => {
		if (running.delete(id)) {
			run('phone_complete', { kind: 'http', request: id, response });
			tick();
		}
	});
}

function fetchScreen(name: string): Promise<void> {
	const known = fetched.get(name);

	if (known) {
		return known;
	}

	const loading = fetch(`${screens}/${name}.bin`)
		.then((response) => {
			if (!response.ok) {
				throw new Error(`The captured screen ${name} answered ${response.status}`);
			}

			return response.arrayBuffer();
		})
		.then((bytes) => {
			phone().loadScreen<JsonValue>(name, new Uint8Array(bytes));
		});

	loading.catch(() => fetched.delete(name));
	fetched.set(name, loading);

	return loading;
}

function handle(effect: PhoneEffect): boolean {
	switch (effect.kind) {
		case 'http': {
			request(effect);

			return true;
		}
		case 'cancelHttp': {
			const id = Number(effect.request);

			running.get(id)?.abort();
			running.delete(id);

			return true;
		}
		case 'load': {
			fetchScreen(String(effect.name))
				.then(tick)
				.catch((error: Error) => post({ event: 'line', line: error.message }));

			return true;
		}
		default:
			return false;
	}
}

function tick() {
	clearTimeout(alarm);

	try {
		const { frames, effects, next } = run<Ticked>('phone_tick', now());
		const told = effects.filter((effect) => !handle(effect));

		keep(frames);
		show();

		if (told.length > 0) {
			post({ event: 'effects', effects: told });
		}

		if (next !== null) {
			alarm = setTimeout(tick, Math.min(LONGEST_SLEEP_MS, Math.max(MOVING_MS, next)));
		}
	} catch (error) {
		post({ event: 'stopped', reason: (error as Error).message });
	}
}

async function boot({ engine: url, screens: from, files: given, setup, style, opened }: PhoneBoot) {
	screens = from;
	write(`${ROOT}/settings.toml`, encoder.encode(SETTINGS));

	for (const file of given) {
		write(`${ROOT}/${file.name}`, file.bytes ?? encoder.encode(file.text ?? ''));
	}

	const flow = fetch(`${screens}/${FIRST_SCREEN}.bin`).then((response) => response.arrayBuffer());
	const module = await WebAssembly.compileStreaming(fetch(url));

	engine = await createPluto(module, (line) => post({ event: 'line', line }), files, answer);

	const plugins = run<JsonValue>('phone_start', { root: `/${ROOT}`, now_ms: now(), ...setup });

	engine.loadScreen<JsonValue>(FIRST_SCREEN, new Uint8Array(await flow));
	fetched.set(FIRST_SCREEN, Promise.resolve());

	if (opened) {
		engine.loadScreen<JsonValue>('opened', opened);
	}

	run('phone_style', style);
	run('phone_boot', null);

	return plugins;
}

async function perform(asked: Exclude<PhoneRequest, { kind: 'drawn' }>): Promise<JsonValue> {
	switch (asked.kind) {
		case 'boot':
			return boot(asked.boot);
		case 'tool': {
			const happened = asked.input as JsonObject | null;

			if (asked.name === 'phone_event' && happened?.kind === 'network') {
				connectAs(happened.mode as PhoneNetwork);
			}

			return run<JsonValue>(asked.name, asked.input);
		}
		case 'screen':
			return phone().loadScreen<JsonValue>(asked.name, asked.bytes);
	}
}

self.addEventListener('message', ({ data }: MessageEvent<PhoneRequest>) => {
	if (data.kind === 'drawn') {
		drawing = false;
		show();

		return;
	}

	perform(data)
		.then((value) => {
			post({ id: data.id, value });
			tick();
		})
		.catch((error: Error) => post({ id: data.id, error: error.message }));
});
