import { Directory, File } from "@bjorn3/browser_wasi_shim";

import { createPluto, type Pluto } from "./pluto.ts";

export type PreviewFile = { name: string; text?: string; bytes?: Uint8Array };

export type PreviewRequest = { id: number; kind: "start"; url: string } | { id: number; kind: "tool"; name: string; input: string } | { id: number; kind: "screen"; name: string; url: string } | { id: number; kind: "plugins"; root: string; files: PreviewFile[] };

export type PreviewMessage =
	| { id: number; value: unknown }
	| { id: number; error: string }
	| { event: "log"; line: string }
	| { event: "pumped"; pumped: unknown };

const PUMP_MS = 100;

const files = new Directory(new Map());
let engine: Promise<Pluto> | undefined;
let pumping = false;

function post(message: PreviewMessage) {
	self.postMessage(message);
}

function folder(parent: Directory, name: string): Directory {
	const existing = parent.contents.get(name);
	if (existing instanceof Directory) return existing;
	const created = new Directory(new Map());
	parent.contents.set(name, created);
	return created;
}

function write(path: string, data: Uint8Array) {
	const parts = path.split("/").filter(Boolean);
	const name = parts.pop();
	if (!name) return;
	parts.reduce(folder, files).contents.set(name, new File(data));
}

async function ready(): Promise<Pluto> {
	if (!engine) throw new Error("The preview engine has not started.");
	return engine;
}

function pump(pluto: Pluto) {
	if (pumping) return;
	pumping = true;
	setInterval(() => post({ event: "pumped", pumped: pluto.tool("plugins_pump", "{}") }), PUMP_MS);
}

async function answer(request: PreviewRequest): Promise<unknown> {
	switch (request.kind) {
		case "start": {
			engine ??= WebAssembly.compileStreaming(fetch(request.url)).then((module) => createPluto(module, (line) => post({ event: "log", line }), files));
			await engine;
			return null;
		}
		case "tool":
			return (await ready()).tool(request.name, request.input);
		case "screen": {
			const pluto = await ready();
			const response = await fetch(request.url);
			if (!response.ok) throw new Error(`Failed to load the captured screen ${request.name}: ${response.status}`);
			return pluto.loadScreen(request.name, new Uint8Array(await response.arrayBuffer()));
		}
		case "plugins": {
			const pluto = await ready();
			files.contents.delete(request.root);
			const encoder = new TextEncoder();
			write(`${request.root}/settings.toml`, new Uint8Array());
			for (const file of request.files) write(`${request.root}/plugins/${file.name}`, file.bytes ?? encoder.encode(file.text ?? ""));
			const started = pluto.tool("plugins_start", JSON.stringify({ root: `/${request.root}` }));
			pump(pluto);
			return started;
		}
	}
}

self.onmessage = async (event: MessageEvent<PreviewRequest>) => {
	const request = event.data;
	try {
		post({ id: request.id, value: await answer(request) });
	} catch (error) {
		post({ id: request.id, error: error instanceof Error ? error.message : String(error) });
	}
};
