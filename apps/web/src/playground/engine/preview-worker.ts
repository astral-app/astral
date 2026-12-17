import { Directory } from '@bjorn3/browser_wasi_shim';

import type { JsonValue } from '~/server/sync';

import { createPluto, type Pluto } from './pluto';

export type PreviewRequest =
	| { id: number; kind: 'start'; url: string }
	| { id: number; kind: 'tool'; name: string; input: string }
	| { id: number; kind: 'screen'; name: string; url: string };

export type PreviewMessage = { id: number; value: JsonValue } | { id: number; error: string };

const files = new Directory(new Map());
let engine: Promise<Pluto> | undefined;

function post(message: PreviewMessage) {
	self.postMessage(message);
}

function ready(): Promise<Pluto> {
	if (!engine) {
		throw new Error('The preview engine has not started.');
	}

	return engine;
}

function start(url: string): Promise<Pluto> {
	engine ??= WebAssembly.compileStreaming(fetch(url)).then((module) =>
		createPluto(module, () => undefined, files),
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
	}
}

self.addEventListener('message', (event: MessageEvent<PreviewRequest>) => {
	const request = event.data;

	answer(request)
		.then((value) => post({ id: request.id, value }))
		.catch((error: Error) => post({ id: request.id, error: error.message }));
});
