import { readFileSync } from 'node:fs';

import type { LuaLibrary } from './docs/lua.ts';
import type { Outline } from './docs/source.ts';
import { studioOutput } from './studio-output.ts';

type Exports = {
	memory: WebAssembly.Memory;
	site_alloc: (size: number) => number;
	site_free: (pointer: number, size: number) => void;
	site_result_length: () => number;
	site_toml: (pointer: number, length: number) => number;
	site_highlight: (
		code: number,
		codeLength: number,
		language: number,
		languageLength: number,
	) => number;
	site_lua_library: (
		source: number,
		sourceLength: number,
		file: number,
		fileLength: number,
	) => number;
	site_mdx: (source: number, sourceLength: number) => number;
	site_doc_outline: (body: number, bodyLength: number, key: number, keyLength: number) => number;
};

export type Run = [text: string, token: string, flags: number];

export type Highlighted = { found: boolean; lines: Run[][] };

const encoder = new TextEncoder();
const decoder = new TextDecoder();
let loaded: Exports | undefined;

function site(): Exports {
	loaded ??= new WebAssembly.Instance(
		new WebAssembly.Module(readFileSync(studioOutput('site.wasm', 'site-wasm', 'site'))),
		{},
	).exports as Exports;

	return loaded;
}

function withText<T>(text: string, use: (pointer: number, length: number) => T): T {
	const exports = site();
	const bytes = encoder.encode(text);
	const pointer = exports.site_alloc(bytes.length);
	new Uint8Array(exports.memory.buffer, pointer, bytes.length).set(bytes);

	try {
		return use(pointer, bytes.length);
	} finally {
		exports.site_free(pointer, bytes.length);
	}
}

function result(pointer: number): string {
	const exports = site();

	return decoder.decode(
		new Uint8Array(exports.memory.buffer, pointer, exports.site_result_length()),
	);
}

export function parseToml(text: string): Record<string, unknown> {
	const parsed = JSON.parse(
		withText(text, (pointer, length) => result(site().site_toml(pointer, length))),
	) as {
		value?: Record<string, unknown>;
		error?: string;
	};

	if (parsed.error !== undefined) {
		throw new Error(`Failed to parse TOML: ${parsed.error}`);
	}

	return parsed.value ?? {};
}

export function highlight(code: string, language: string): Highlighted {
	return JSON.parse(
		withText(code, (codePointer, codeLength) =>
			withText(language, (languagePointer, languageLength) =>
				result(
					site().site_highlight(codePointer, codeLength, languagePointer, languageLength),
				),
			),
		),
	) as Highlighted;
}

export function parseLuaLibrary(source: string, file: string): LuaLibrary {
	return JSON.parse(
		withText(source, (sourcePointer, sourceLength) =>
			withText(file, (filePointer, fileLength) =>
				result(
					site().site_lua_library(sourcePointer, sourceLength, filePointer, fileLength),
				),
			),
		),
	) as LuaLibrary;
}

export function compileMdx(source: string, path: string): string {
	const compiled = JSON.parse(
		withText(source, (pointer, length) => result(site().site_mdx(pointer, length))),
	) as { code?: string; error?: string };

	if (compiled.error !== undefined) {
		throw new Error(`Failed to compile ${path}: ${compiled.error}`);
	}

	return compiled.code ?? '';
}

export function docOutline(body: string, key: string): Outline {
	const read = JSON.parse(
		withText(body, (bodyPointer, bodyLength) =>
			withText(key, (keyPointer, keyLength) =>
				result(site().site_doc_outline(bodyPointer, bodyLength, keyPointer, keyLength)),
			),
		),
	) as { outline?: Outline; error?: string };

	if (read.error !== undefined) {
		throw new Error(`Failed to outline ${key}: ${read.error}`);
	}

	return read.outline ?? { toc: [], search: [] };
}
