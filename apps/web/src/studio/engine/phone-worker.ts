import { Directory, File } from '@bjorn3/browser_wasi_shim';

import type { JsonObject, JsonValue } from '~/json';
import type { PackFace } from '~/studio/builders/font-pack';

import {
	connectAs,
	decideWith,
	exchange,
	exchangeNow,
	isOffline,
	LOST_CONNECTION,
	relayAs,
	type HttpOptions,
} from './phone-http';
import { readDisk, sameDisk, writeDisk, type PhoneDisk } from './phone-disk';
import type { JobOrder } from './job-worker';
import { performJob } from './phone-jobs';
import { cutSockets, performSocket } from './phone-sockets';
import { PanicNote } from './reliable';
import { createPluto, type Pluto, type Resume, type ToolName } from './pluto';
import type { KeptAnswer } from './rust/phone-har.gen';
import type { Shown, Turn } from './rust/phone-page-loop.gen';
import type { Frame } from './rust/phone-simulator.gen';
import type { Style } from './rust/studio-phone.gen';
import type { Tools } from './rust/tools.gen';
import { setPhoneClock, skipPhoneClock, wallMs } from './phone-clock';
import { measureInFont } from './phone-ruler';
import { wordsIn } from './phone-words';
import { hasFonts, usePackFaces } from './pack-fonts';
import type { CompiledEngine } from './compiled-engine';
import type { NetworkName } from './network-profiles';
import { type FrameMailbox, postFrames, wasTaken } from './frame-mailbox';
import {
	packSnapshot,
	readSnapshot,
	snapshotKey,
	unpackSnapshot,
	writeSnapshot,
} from './phone-snapshot';
import { SCREEN_URLS, screenUrl } from './screens';

export type PhoneFile = { name: string; text?: string; bytes?: Uint8Array };

export type PhoneBoot = {
	engine: CompiledEngine;
	files: PhoneFile[];
	setup: JsonObject;
	style: Style;
	opened?: Uint8Array;
	disk?: string;
	/** Whether the phone only reads the disk and never reaches a real server, as it stands in for another. */
	standsIn?: boolean;
	isolated?: boolean;
	session: string | null;
	/** The phone's connection from its first moment on, online by default. */
	network?: NetworkName;
	har?: JsonValue;
	/** The answers the author wrote for the addon's requests. */
	answers?: KeptAnswer[];
	chaos?: number;
	mailbox?: FrameMailbox;
};

export type PhoneRequest =
	| { id: number; kind: 'boot'; boot: PhoneBoot }
	| { id: number; kind: 'network'; profile: NetworkName }
	| { id: number; kind: 'tool'; name: ToolName; input: Tools[ToolName]['input'] }
	| { id: number; kind: 'screen'; name: string; bytes: Uint8Array }
	| { id: number; kind: 'save'; disk?: string }
	| { kind: 'session'; session: string | null }
	| { kind: 'clock'; offset: number; skipped: number }
	| { kind: 'drawn' };

export type PackFontRequest = { family: string | null; faces: PackFace[] };

export type PhoneFrame = Frame;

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

type Delivered = Omit<Turn, 'requests' | 'effects'> & {
	requests: PhoneEffect[];
	effects: PhoneEffect[];
};

const SETTINGS = '[astral]\ndeveloper-mode = true\n';
const ROOT = 'phone';
const FIRST_SCREEN = 'flow';

const files = new Directory(new Map());
const encoder = new TextEncoder();
const decoder = new TextDecoder();
const sent = new Map<string, Uint8Array>();
const running = new Map<number, AbortController>();
const fetched = new Map<string, Promise<void>>();
let engine: Pluto | undefined;
let alarm: ReturnType<typeof setTimeout> | undefined;
let mailbox: FrameMailbox | undefined;
let panic = new PanicNote();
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

function run<Name extends ToolName>(name: Name, input: Tools[Name]['input']): Tools[Name]['reply'] {
	return phone().tool(name, input);
}

function answer(question: JsonValue): JsonValue {
	const asked = question as JsonObject;

	switch (asked.kind) {
		case 'measure_text':
			return measureInFont(String(asked.text), String(asked.font));
		case 'skip':
			skipPhoneClock(Number(asked.ms));

			return true;
		case 'words':
			return wordsIn(String(asked.text));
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

function filesIn(from: Directory, prefix = ''): [string, Uint8Array][] {
	return [...from.contents].flatMap(([name, entry]): [string, Uint8Array][] => {
		const path = `${prefix}${name}`;

		if (entry instanceof Directory) {
			return filesIn(entry, `${path}/`);
		}

		return entry instanceof File ? [[path, entry.data]] : [];
	});
}

async function save() {
	clearTimeout(saving);

	if (!diskKey || !engine) {
		return;
	}

	const held = new Map(filesIn(folder(files, ROOT)));
	const next: PhoneDisk = new Map(
		run('phone_saving', [...held.keys()]).map((path) => [path, held.get(path)!.slice()]),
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

let wanted = new Set<string>();

function sendPictures(): boolean {
	const fresh = [...wanted].flatMap((path) => {
		const data = read(path);

		if (!data || sent.get(path) === data) {
			return [];
		}

		sent.set(path, data);

		return [{ path, data: new Blob([data.slice()]) }];
	});

	wanted = new Set();

	if (fresh.length > 0) {
		post({ event: 'files', files: fresh });
	}

	return fresh.length > 0;
}

function present(showing: Shown | null) {
	if (showing?.way === 'message') {
		post({ event: 'frames', frames: showing.frames });
	} else if (showing && mailbox && !postFrames(mailbox, showing.frames)) {
		present(run('phone_did_not_fit', null));
	}
}

function show() {
	const fresh_pictures = sendPictures();

	present(run('phone_show', { fresh_pictures, taken: mailbox ? wasTaken(mailbox) : null }));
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

async function screenBytes(name: string): Promise<Uint8Array> {
	const response = await fetch(screenUrl(name));

	if (!response.ok) {
		throw new Error(`The captured screen ${name} answered ${response.status}`);
	}

	return new Uint8Array(await response.arrayBuffer());
}

function fetchScreen(name: string): Promise<void> {
	const known = fetched.get(name);

	if (known) {
		return known;
	}

	const loading = screenBytes(name).then((bytes) => {
		phone().loadScreen<JsonValue>(name, bytes);
	});

	loading.catch(() => fetched.delete(name));
	fetched.set(name, loading);

	return loading;
}

let isolated = false;
let compiled: WebAssembly.Module | undefined;

function runJob(effect: PhoneEffect) {
	if (!compiled) {
		return;
	}

	performJob(compiled, effect as unknown as JobOrder, (reply) => {
		run('phone_complete', { kind: 'job', ...reply });
		tick();
	});
}

function connect(network: NetworkName) {
	const reach = isolated ? 'offline' : network;

	connectAs(reach);

	if (reach === 'offline') {
		running.forEach((control) => control.abort(LOST_CONNECTION));
		cutSockets();
	}
}

function socketHappened(id: number, happened: JsonObject, finished: boolean) {
	run('phone_complete', { kind: 'socket', request: id, happened, finished });
	tick();
}

function performRequest(effect: PhoneEffect) {
	switch (effect.kind) {
		case 'http':
			request(effect);
			break;
		case 'cancelHttp': {
			const id = Number(effect.request);

			running.get(id)?.abort();
			running.delete(id);
			break;
		}
		case 'socket':
		case 'socketSend':
		case 'socketClose':
			performSocket(effect, isOffline(), socketHappened);
			break;
		case 'job':
			runJob(effect);
			break;
		case 'load':
			fetchScreen(String(effect.name))
				.then(tick)
				.catch((error: Error) => post({ event: 'line', line: error.message }));
			break;
	}
}

function sendSounds(effects: PhoneEffect[]) {
	const sounds = effects.filter((effect) => effect.kind === 'sound');

	if (sounds.length > 0) {
		sounds.forEach((sound) => wanted.add(String(sound.path)));
		sendPictures();
	}
}

function tick() {
	clearTimeout(alarm);

	try {
		const { requests, effects, pictures, shows, wake_ms, save_ms } = run(
			'phone_turn',
			now(),
		) as Delivered;

		requests.forEach(performRequest);
		pictures.forEach((path) => wanted.add(path));

		if (shows) {
			show();
		}

		sendSounds(effects);

		if (effects.length > 0) {
			post({ event: 'effects', effects });
		}

		if (save_ms !== null) {
			saving = setTimeout(() => void save(), save_ms);
		}

		if (wake_ms !== null) {
			alarm = setTimeout(tick, wake_ms);
		}
	} catch (error) {
		post({ event: 'stopped', reason: panic.reason(error as Error) });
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

const REWRITTEN_EACH_BOOT = /^catalog-refreshed-at = .*$/gm;

function stableBytes(path: string, data: Uint8Array): Uint8Array {
	if (path !== 'settings.toml') {
		return data;
	}

	return encoder.encode(decoder.decode(data).replace(REWRITTEN_EACH_BOOT, ''));
}

function bootKey(identity: string, boot: PhoneBoot): Promise<string> {
	const { files: given, opened, setup, style, session, network, har, answers, chaos } = boot;

	return snapshotKey([
		identity,
		JSON.stringify(SCREEN_URLS),
		JSON.stringify({ setup, style, session, network, har, answers, chaos }),
		...[...disk].flatMap(([path, data]) => [path, stableBytes(path, data)]),
		...given.flatMap((file) => [file.name, file.bytes ?? file.text ?? '']),
		opened ?? '',
	]);
}

function heard(line: string) {
	panic.hear(line);
	post({ event: 'line', line });
}

function makeEngine(module: WebAssembly.Module, resume?: Resume): Promise<Pluto> {
	panic = new PanicNote();

	return createPluto(module, heard, files, answer, resume);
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
	const { files: given, setup, style, opened, disk: key } = asked;
	const { session, har, answers, chaos, mailbox: shared } = asked;
	const started = performance.now();

	mailbox = shared;
	compiled = asked.engine.module;
	signIn(session);
	const network = asked.network ?? 'online';

	isolated = Boolean(asked.standsIn || asked.isolated);
	connect(network);

	if (key) {
		diskKey = key;
		disk = await readDisk(key);
	}

	if (asked.standsIn) {
		diskKey = undefined;
	}

	const { module, identity } = asked.engine;
	const lookup = await bootKey(identity, asked);

	decideWith({ tool: (name, input) => phone().tool(name, input) });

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

	const flow = screenBytes(FIRST_SCREEN);

	engine = await makeEngine(module);

	if (har) {
		run('phone_har', { kind: 'load', har });
	}

	if (answers?.length) {
		run('phone_har', { kind: 'keep', answers });
	}

	if (chaos !== undefined) {
		run('phone_chaos', { seed: chaos });
	}

	const plugins = run('phone_start', {
		root: `/${ROOT}`,
		now_ms: now(),
		...setup,
		network,
		jobs_elsewhere: true,
	});

	engine.loadScreen<JsonValue>(FIRST_SCREEN, await flow);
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
		case 'network':
			connect(asked.profile);

			return run('phone_event', { kind: 'network', mode: asked.profile });
		case 'tool': {
			const happened = asked.input as JsonObject | null;

			if (asked.name === 'text_pack_font') {
				const { family, faces } = asked.input as PackFontRequest;

				if (hasFonts(self)) {
					await usePackFaces(self.fonts, family ? faces : []);
				}
			}

			if (
				(asked.name === 'phone_hunt' && happened?.command === 'begin') ||
				(asked.name === 'phone_judge' && happened?.command === 'try') ||
				(asked.name === 'phone_silence' && happened?.command === 'explain')
			) {
				const names = run('phone_hunt', { command: 'screens' }) as string[];

				await Promise.all(names.map(fetchScreen));
			}

			return run(asked.name, asked.name === 'phone_crawl' ? { now: now() } : asked.input);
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
		run('phone_drawn', null);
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
		.catch((error: Error) => {
			post({ id: data.id, error: error.message });

			if (error instanceof WebAssembly.RuntimeError) {
				post({ event: 'stopped', reason: panic.reason(error) });
			}
		});
});
