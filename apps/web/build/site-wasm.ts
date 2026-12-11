import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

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
};

export type Run = [text: string, token: string, flags: number];

export type Highlighted = { found: boolean; lines: Run[][] };

const wasmPath = resolve(import.meta.dirname, '../../../packages/site/site.wasm');
const encoder = new TextEncoder();
const decoder = new TextDecoder();
let loaded: Exports | undefined;

function site(): Exports {
	loaded ??= new WebAssembly.Instance(new WebAssembly.Module(readFileSync(wasmPath)), {})
		.exports as Exports;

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

	return decoder.decode(new Uint8Array(exports.memory.buffer, pointer, exports.site_result_length()));
}

export function parseToml(text: string): Record<string, unknown> {
	const parsed = JSON.parse(withText(text, (pointer, length) => result(site().site_toml(pointer, length)))) as {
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
				result(site().site_highlight(codePointer, codeLength, languagePointer, languageLength)),
			),
		),
	) as Highlighted;
}
