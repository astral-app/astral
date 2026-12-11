import { Directory, File } from '@bjorn3/browser_wasi_shim';

import type { JsonValue } from '~/server/sync';

import { createPluto, type Pluto } from './pluto';

export type PreviewFile = { name: string; text?: string; bytes?: Uint8Array };

export type PreviewRequest =
	| { id: number; kind: 'start'; url: string }
	| { id: number; kind: 'tool'; name: string; input: string }
	| { id: number; kind: 'screen'; name: string; url: string }
	| { id: number; kind: 'plugins'; root: string; files: PreviewFile[] };

export type PreviewMessage =
	| { id: number; value: JsonValue }
	| { id: number; error: string }
	| { event: 'log'; line: string }
	| { event: 'pumped'; pumped: JsonValue };

const PUMP_MS = 100;

const files = new Directory(new Map());
let engine: Promise<Pluto> | undefined;
let pumping = false;

function post(message: PreviewMessage) {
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

	if (!name) {
		return;
	}

	let parent = files;

	for (const part of parts) {
		parent = folder(parent, part);
	}

	parent.contents.set(name, new File(data));
}

function ready(): Promise<Pluto> {
	if (!engine) {
		throw new Error('The preview engine has not started.');
	}

	return engine;
}

function pump(pluto: Pluto) {
	if (pumping) {
		return;
	}

	pumping = true;
	setInterval(
		() => post({ event: 'pumped', pumped: pluto.tool<JsonValue>('plugins_pump', '{}') }),
		PUMP_MS,
	);
}

function start(url: string): Promise<Pluto> {
	engine ??= WebAssembly.compileStreaming(fetch(url)).then((module) =>
		createPluto(module, (line) => post({ event: 'log', line }), files),
	);

	return engine;
}

async function loadScreen(name: string, url: string): Promise<JsonValue> {
	const pluto = await ready();
	const response = await fetch(url);

	if (!response.ok) {
		throw new Error(`Failed to load the captured screen ${name}: ${response.status}`);
	}

	return pluto.loadScreen<JsonValue>(name, new Uint8Array(await response.arrayBuffer()));
}

async function startPlugins(root: string, plugins: PreviewFile[]): Promise<JsonValue> {
	const pluto = await ready();
	const encoder = new TextEncoder();

	files.contents.delete(root);
	write(`${root}/settings.toml`, new Uint8Array());

	for (const file of plugins) {
		write(`${root}/plugins/${file.name}`, file.bytes ?? encoder.encode(file.text ?? ''));
	}

	const started = pluto.tool<JsonValue>('plugins_start', JSON.stringify({ root: `/${root}` }));

	pump(pluto);

	return started;
}

async function answer(request: PreviewRequest): Promise<JsonValue> {
	switch (request.kind) {
		case 'start': {
			await start(request.url);

			return null;
		}
		case 'tool': {
			return (await ready()).tool<JsonValue>(request.name, request.input);
		}
		case 'screen': {
			return loadScreen(request.name, request.url);
		}
		case 'plugins': {
			return startPlugins(request.root, request.files);
		}
	}
}

self.addEventListener('message', (event: MessageEvent<PreviewRequest>) => {
	const request = event.data;

	answer(request)
		.then((value) => post({ id: request.id, value }))
		.catch((error: Error) => post({ id: request.id, error: error.message }));
});
