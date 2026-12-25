import { Directory } from '@bjorn3/browser_wasi_shim';

import type { JsonValue } from '~/json';

import { createPluto, type ToolName } from './pluto';
import { ReliableEngine } from './reliable';

export type PreviewRequest =
	| { id: number; kind: 'start'; module: WebAssembly.Module }
	| { id: number; kind: 'tool'; name: ToolName; input: string }
	| { id: number; kind: 'screen'; name: string; url: string };

export type PreviewMessage = { id: number; value: JsonValue } | { id: number; error: string };

const files = new Directory(new Map());
const screens = new Map<string, Uint8Array>();
let engine: ReliableEngine | undefined;
let starting: Promise<void> | undefined;

function post(message: PreviewMessage) {
	self.postMessage(message);
}

async function ready(): Promise<ReliableEngine> {
	await starting;

	if (!engine) {
		throw new Error('The preview engine has not started.');
	}

	return engine;
}

function putScreen(on: ReliableEngine, name: string, bytes: Uint8Array): JsonValue {
	return on.run(
		'screen',
		() => name,
		(pluto) => pluto.loadScreen<JsonValue>(name, bytes),
	);
}

function start(module: WebAssembly.Module): Promise<void> {
	if (!starting) {
		const started = new ReliableEngine(
			(print) => createPluto(module, print, files),
			() => undefined,
		);

		started.onReplaced(() => {
			for (const [name, bytes] of screens) putScreen(started, name, bytes);
		});
		engine = started;
		starting = started.start();
	}

	return starting;
}

async function loadScreen(name: string, url: string): Promise<JsonValue> {
	const running = await ready();
	const response = await fetch(url);

	if (!response.ok) {
		throw new Error(`Failed to load the captured screen ${name}: ${response.status}`);
	}

	const bytes = new Uint8Array(await response.arrayBuffer());
	const screen = putScreen(running, name, bytes);

	screens.set(name, bytes);

	return screen;
}

async function runTool(name: ToolName, input: string): Promise<JsonValue> {
	return (await ready()).run(
		name,
		() => input,
		(pluto) => pluto.answer(name, input),
	);
}

async function answer(request: PreviewRequest): Promise<JsonValue> {
	switch (request.kind) {
		case 'start': {
			await start(request.module);

			return null;
		}
		case 'tool': {
			return runTool(request.name, request.input);
		}
		case 'screen': {
			return loadScreen(request.name, request.url);
		}
	}
}

self.addEventListener('message', (event: MessageEvent<PreviewRequest>) => {
	const request = event.data;

	answer(request)
		.then((value) => post({ id: request.id, value }))
		.catch((error: Error) => post({ id: request.id, error: error.message }));
});
