import { Directory, File } from '@bjorn3/browser_wasi_shim';

import type { JsonObject, JsonValue } from '~/json';
import type { PackFace } from '~/studio/builders/font-pack';

import {
	connectAs,
	exchange,
	exchangeNow,
	relayAs,
	shapeAnswersWith,
	type HttpOptions,
	type PhoneNetwork,
} from './phone-http';
import { isKept, readDisk, sameDisk, writeDisk, type PhoneDisk } from './phone-disk';
import { createPluto, type Pluto, type Resume } from './pluto';
import { setPhoneClock, wallMs } from './phone-clock';
import { measureInFont } from './phone-ruler';
import { hasFonts, usePackFaces } from './pack-fonts';
import { type FrameMailbox, postFrames, wasTaken } from './frame-mailbox';
import {
	packSnapshot,
	readSnapshot,
	snapshotKey,
	unpackSnapshot,
	writeSnapshot,
} from './phone-snapshot';

export type PhoneFile = { name: string; text?: string; bytes?: Uint8Array };

export type PhoneBoot = {
	engine: string;
	screens: string;
	files: PhoneFile[];
	setup: JsonObject;
	style: JsonObject;
	opened?: Uint8Array;
	disk?: string;
	session: string | null;
	har?: JsonValue;
	chaos?: number;
	mailbox?: FrameMailbox;
};

export type PhoneRequest =
	| { id: number; kind: 'boot'; boot: PhoneBoot }
	| { id: number; kind: 'tool'; name: string; input: JsonValue }
	| { id: number; kind: 'screen'; name: string; bytes: Uint8Array }
	| { id: number; kind: 'save'; disk?: string }
	| { kind: 'session'; session: string | null }
	| { kind: 'clock'; offset: number; skipped: number }
	| { kind: 'drawn' };

export type PackFontRequest = { family: string | null; faces: PackFace[] };

export type PhoneFrame = {
	tree: JsonValue;
	page: number;
	depth: number;
	route: string;
	motion: 'push' | 'sheet' | 'step' | null;
	taps: number[];
	holds: number[];
	activity: number;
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
const SAVE_AFTER_MS = 750;

const files = new Directory(new Map());
const encoder = new TextEncoder();
const decoder = new TextDecoder();
const sent = new Map<string, Uint8Array>();
const running = new Map<number, AbortController>();
const fetched = new Map<string, Promise<void>>();
let engine: Pluto | undefined;
let screens = '';
let alarm: ReturnType<typeof setTimeout> | undefined;
let kept: PhoneFrame[] = [];
let unread: PhoneFrame[] = [];
let mailbox: FrameMailbox | undefined;
let drawing = false;
let diskKey: string | undefined;
let disk: PhoneDisk = new Map();
let saving: ReturnType<typeof setTimeout> | undefined;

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
	return wallMs();
}

function run<T>(name: string, input: JsonValue): T {
	return phone().tool<T>(name, JSON.stringify(input));
}

function answer(question: JsonValue): JsonValue {
	const asked = question as JsonObject;

	switch (asked.kind) {
		case 'measure_text':
			return measureInFont(String(asked.text), String(asked.font));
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

function keptFiles(from: Directory, prefix = ''): [string, Uint8Array][] {
	return [...from.contents].flatMap(([name, entry]): [string, Uint8Array][] => {
		const path = `${prefix}${name}`;

		if (entry instanceof Directory) {
			return keptFiles(entry, `${path}/`);
		}

		return entry instanceof File && isKept(path) ? [[path, entry.data]] : [];
	});
}

async function save() {
	clearTimeout(saving);
	saving = undefined;

	if (!diskKey || !engine) {
		return;
	}

	const next: PhoneDisk = new Map(
		keptFiles(folder(files, ROOT)).map(([path, data]) => [path, data.slice()]),
	);

	if (sameDisk(disk, next)) {
		return;
	}

	disk = next;

	if (!(await writeDisk(diskKey, next))) {
		diskKey = undefined;
		post({
			event: 'line',
			line: 'The browser did not keep what the phone stored, so it is gone after a restart.',
		});
	}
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

function sendPictures(frames: PhoneFrame[]): boolean {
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

	return fresh.length > 0;
}

function collapse(into: PhoneFrame[], frames: PhoneFrame[]) {
	for (const frame of frames) {
		if (into.at(-1)?.page === frame.page) {
			into.pop();
		}

		into.push(frame);
	}
}

function keep(frames: PhoneFrame[]) {
	collapse(kept, frames);
}

function showShared(shared: FrameMailbox): boolean {
	if (sendPictures(kept)) {
		return false;
	}

	if (wasTaken(shared)) {
		unread = [];
	}

	const pending = [...unread];

	collapse(pending, kept);

	if (!postFrames(shared, pending)) {
		return false;
	}

	unread = pending;
	kept = [];

	return true;
}

function show() {
	if (kept.length === 0) {
		return;
	}

	if (mailbox && showShared(mailbox)) {
		return;
	}

	if (drawing) {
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
	saving ??= setTimeout(() => void save(), SAVE_AFTER_MS);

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

function signIn(session: string | null) {
	relayAs(session, (host) =>
		post({
			event: 'effects',
			effects: [
				{
					kind: 'note',
					text: `${host} does not answer web pages, so its requests go through api.astral.llc`,
				},
			],
		}),
	);
}

function replaceFiles(next: Directory) {
	files.contents.clear();

	for (const [name, entry] of next.contents) {
		files.contents.set(name, entry);
	}
}

function engineIdentity(url: string, response: Response): string {
	const header = (name: string) => response.headers.get(name) ?? '';

	return [url, header('etag'), header('last-modified'), header('content-length')].join('|');
}

const REWRITTEN_EACH_BOOT = /^catalog-refreshed-at = .*$/gm;

function stableBytes(path: string, data: Uint8Array): Uint8Array {
	if (path !== 'settings.toml') {
		return data;
	}

	return encoder.encode(decoder.decode(data).replace(REWRITTEN_EACH_BOOT, ''));
}

function bootKey(identity: string, boot: PhoneBoot): Promise<string> {
	const { files: given, opened, setup, style, session, har, chaos } = boot;

	return snapshotKey([
		identity,
		screens,
		JSON.stringify({ setup, style, session, har, chaos }),
		...[...disk].flatMap(([path, data]) => [path, stableBytes(path, data)]),
		...given.flatMap((file) => [file.name, file.bytes ?? file.text ?? '']),
		opened ?? '',
	]);
}

function makeEngine(module: WebAssembly.Module, resume?: Resume): Promise<Pluto> {
	return createPluto(module, (line) => post({ event: 'line', line }), files, answer, resume);
}

async function resumeFrom(key: string, module: WebAssembly.Module): Promise<JsonValue | undefined> {
	const saved = await readSnapshot(key);

	if (!saved) {
		return undefined;
	}

	try {
		const snapshot = unpackSnapshot(saved);

		replaceFiles(snapshot.files);
		engine = await makeEngine(module, snapshot);

		for (const name of snapshot.screens) {
			fetched.set(name, Promise.resolve());
		}

		return snapshot.booted as JsonValue;
	} catch (error) {
		console.warn(`Failed to resume the phone from snapshot ${key}:`, error);
		files.contents.clear();
		engine = undefined;

		return undefined;
	}
}

function takeSnapshot(booted: JsonValue) {
	const { memory, fds } = phone().capture();

	return packSnapshot(memory, files, fds, [...fetched.keys()], booted);
}

async function boot(asked: PhoneBoot) {
	const { engine: url, screens: from, files: given, setup, style, opened, disk: key } = asked;
	const { session, har, chaos, mailbox: shared } = asked;
	const started = performance.now();

	mailbox = shared;
	signIn(session);
	screens = from;

	if (key) {
		diskKey = key;
		disk = await readDisk(key);
	}

	const response = await fetch(url);
	const identity = engineIdentity(url, response);
	const module = await WebAssembly.compileStreaming(response);
	const lookup = await bootKey(identity, asked);

	shapeAnswersWith((raw) => phone().tool<JsonValue>('net_answer', JSON.stringify(raw)));

	const resumed = await resumeFrom(lookup, module);

	if (resumed !== undefined) {
		post({
			event: 'line',
			line: `Opened from a snapshot in ${Math.round(performance.now() - started)} ms.`,
		});

		return resumed;
	}

	write(`${ROOT}/settings.toml`, encoder.encode(SETTINGS));

	for (const [path, data] of disk) {
		write(`${ROOT}/${path}`, data.slice());
	}

	for (const file of given) {
		write(`${ROOT}/${file.name}`, file.bytes ?? encoder.encode(file.text ?? ''));
	}

	const flow = fetch(`${screens}/${FIRST_SCREEN}.bin`).then((answered) => answered.arrayBuffer());

	engine = await makeEngine(module);

	if (har) {
		run('phone_har', { kind: 'load', har });
	}

	if (chaos !== undefined) {
		run('phone_chaos', { seed: chaos });
	}

	const plugins = run<JsonValue>('phone_start', { root: `/${ROOT}`, now_ms: now(), ...setup });

	engine.loadScreen<JsonValue>(FIRST_SCREEN, new Uint8Array(await flow));
	fetched.set(FIRST_SCREEN, Promise.resolve());

	if (opened) {
		engine.loadScreen<JsonValue>('opened', opened);
	}

	run('phone_style', style);
	run('phone_boot', null);

	const packed = takeSnapshot(plugins);

	await save();
	void bootKey(identity, asked).then((key) => writeSnapshot(key, packed));
	post({ event: 'line', line: `Booted in ${Math.round(performance.now() - started)} ms.` });

	return plugins;
}

async function perform(asked: Extract<PhoneRequest, { id: number }>): Promise<JsonValue> {
	switch (asked.kind) {
		case 'boot':
			return boot(asked.boot);
		case 'tool': {
			const happened = asked.input as JsonObject | null;

			if (asked.name === 'phone_event' && happened?.kind === 'network') {
				connectAs(happened.mode as PhoneNetwork);
			}

			if (asked.name === 'text_pack_font') {
				const { family, faces } = asked.input as PackFontRequest;

				if (hasFonts(self)) {
					await usePackFaces(self.fonts, family ?? '', family ? faces : []);
				}
			}

			return run<JsonValue>(
				asked.name,
				asked.name === 'phone_crawl' ? { now: now() } : asked.input,
			);
		}
		case 'save':
			if (asked.disk && asked.disk !== diskKey) {
				diskKey = asked.disk;
				disk = new Map();
			}

			await save();

			return null;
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

	if (data.kind === 'clock') {
		setPhoneClock(data.offset, data.skipped);

		if (engine) {
			tick();
		}

		return;
	}

	if (data.kind === 'session') {
		signIn(data.session);

		return;
	}

	perform(data)
		.then((value) => {
			post({ id: data.id, value });
			tick();
		})
		.catch((error: Error) => post({ id: data.id, error: error.message }));
});
