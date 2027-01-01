import {
	ConsoleStdout,
	type Directory,
	type Fd,
	File,
	OpenFile,
	PreopenDirectory,
	WASI,
} from '@bjorn3/browser_wasi_shim';

import type { JsonValue } from '~/json';

import { type Faces, faceName, pageFaces } from './discord-faces';
import { monotonicMs, wallMs } from './phone-clock';
import type { Tools } from './rust/tools.gen';

const ERRNO_SUCCESS = 0;
const ERRNO_BADF = 8;
const ERRNO_NOSYS = 52;
const STDOUT = 1;
const STDERR = 2;
const NANOSECONDS_PER_MICROSECOND = 1000n;

type Exports = {
	memory: WebAssembly.Memory;
	_initialize(): void;
	studio_alloc(size: number): number;
	studio_free(pointer: number, size: number): void;
	studio_test(harness: number, source: number): number;
	studio_tool(name: number, input: number): number;
	studio_load_screen?(name: number, bytes: number, length: number): number;
};

type Reply = { value: unknown } | { error: string };

type WasiImports = Record<string, WebAssembly.ImportValue>;

export type Ask = (question: JsonValue) => JsonValue;

function unwrap<T>(text: string): T {
	const reply = JSON.parse(text) as Reply;

	if ('error' in reply) {
		throw new Error(reply.error);
	}

	return reply.value as T;
}

export type ToolName = keyof Tools;

/**
 * Writes a tool's input as the engine reads it: text as it is, anything else as JSON.
 * @param input The input.
 * @returns The text to pass to the engine.
 */
export function toolText(input: Tools[ToolName]['input']): string {
	return typeof input === 'string' ? input : JSON.stringify(input);
}

export type Pluto = {
	test(harness: string, source: string): string;
	tool<Name extends ToolName>(name: Name, input: Tools[Name]['input']): Tools[Name]['reply'];
	answer(name: ToolName, input: string): JsonValue;
	reply(name: ToolName, input: string): string;
	loadScreen<T>(name: string, bytes: Uint8Array): T;
	capture(): { memory: Uint8Array; fds: (Fd | undefined)[] };
};

/** Memory and open files to continue from instead of a fresh start. */
export type Resume = {
	memory: Uint8Array;
	fds: (preopen: PreopenDirectory) => (Fd | undefined)[];
};

const PAGE_BYTES = 65536;

function restoreMemory(memory: WebAssembly.Memory, saved: Uint8Array) {
	const missing = Math.ceil((saved.length - memory.buffer.byteLength) / PAGE_BYTES);

	if (missing > 0) {
		memory.grow(missing);
	}

	const target = new Uint8Array(memory.buffer);

	target.set(saved);
	target.fill(0, saved.length);
}

function restoreFds(shim: WASI, resume: Resume) {
	const preopen = shim.fds[3];

	if (!(preopen instanceof PreopenDirectory)) {
		throw new Error('The phone has no file system to resume into.');
	}

	const restored = resume.fds(preopen);

	shim.fds = restored.map((fd, index) => (index < 4 ? shim.fds[index] : fd)) as Fd[];
}

const REALTIME_CLOCK = 0;

class Exit extends Error {
	constructor(readonly code: number) {
		super(`exited with ${code}`);
	}
}

function clockTimeGet(memory: () => WebAssembly.Memory) {
	return (clock: number, _precision: bigint, out: number) => {
		const microseconds = BigInt(
			Math.round((clock === REALTIME_CLOCK ? wallMs() : monotonicMs()) * 1000),
		);

		new DataView(memory().buffer).setBigUint64(
			out,
			microseconds * NANOSECONDS_PER_MICROSECOND,
			true,
		);

		return ERRNO_SUCCESS;
	};
}

function wasi(memory: () => WebAssembly.Memory, print: (line: string) => void) {
	const view = () => new DataView(memory().buffer);
	const bytes = () => new Uint8Array(memory().buffer);
	const decoder = new TextDecoder();
	const pending: Record<number, string> = { [STDOUT]: '', [STDERR]: '' };

	function flush(fd: number, text: string) {
		const lines = (pending[fd] + text).split('\n');

		pending[fd] = lines.pop() ?? '';

		for (const line of lines) print(line);
	}

	return {
		fd_write(fd: number, iovs: number, count: number, written: number) {
			if (fd !== STDOUT && fd !== STDERR) {
				return ERRNO_BADF;
			}

			let total = 0;

			for (let index = 0; index < count; index += 1) {
				const pointer = view().getUint32(iovs + index * 8, true);
				const length = view().getUint32(iovs + index * 8 + 4, true);

				flush(fd, decoder.decode(bytes().subarray(pointer, pointer + length)));
				total += length;
			}

			view().setUint32(written, total, true);

			return ERRNO_SUCCESS;
		},
		clock_time_get: clockTimeGet(memory),
		random_get(pointer: number, length: number) {
			crypto.getRandomValues(bytes().subarray(pointer, pointer + length));

			return ERRNO_SUCCESS;
		},
		environ_sizes_get(count: number, size: number) {
			view().setUint32(count, 0, true);
			view().setUint32(size, 0, true);

			return ERRNO_SUCCESS;
		},
		environ_get: () => ERRNO_SUCCESS,
		fd_fdstat_get: (fd: number) => (fd <= STDERR ? ERRNO_SUCCESS : ERRNO_BADF),
		fd_prestat_get: () => ERRNO_BADF,
		fd_prestat_dir_name: () => ERRNO_BADF,
		fd_close: () => ERRNO_SUCCESS,
		fd_fdstat_set_flags: () => ERRNO_NOSYS,
		fd_read: () => ERRNO_NOSYS,
		fd_renumber: () => ERRNO_NOSYS,
		fd_seek: () => ERRNO_NOSYS,
		path_open: () => ERRNO_NOSYS,
		proc_exit(code: number): never {
			throw new Exit(code);
		},
	};
}

function isExports(value: WebAssembly.Exports): value is WebAssembly.Exports & Exports {
	return value.memory instanceof WebAssembly.Memory && typeof value.studio_tool === 'function';
}

function fileSystem(root: Directory, printErr: (line: string) => void) {
	const output = ConsoleStdout.lineBuffered(printErr);

	return new WASI(
		[],
		[],
		[new OpenFile(new File([])), output, output, new PreopenDirectory('/', root.contents)],
		{ debug: false },
	);
}

/**
 * Instantiates a compiled engine and wraps its entry points.
 * @param module The compiled preview.wasm.
 * @param printErr Receives each line the engine prints.
 * @param root A file system for the simulated phone, which reads plugins and settings from disk.
 * @param ask Answers what the simulated phone needs at once, such as a text's width.
 * @param resume Memory and open files to continue from.
 * @param faces The fonts it measures text with.
 * @returns The engine.
 */
export async function createPluto(
	module: WebAssembly.Module,
	printErr: (line: string) => void,
	root?: Directory,
	ask: Ask = () => null,
	resume?: Resume,
	faces: Promise<Faces> = pageFaces(),
): Promise<Pluto> {
	const fonts = await faces;
	const holder: { exports?: Exports; answer?: (question: number) => number } = {};
	const shim = root ? fileSystem(root, printErr) : undefined;
	const memory = () => (holder.exports as Exports).memory;
	const system: WasiImports = shim
		? { ...shim.wasiImport, clock_time_get: clockTimeGet(memory) }
		: wasi(memory, printErr);

	for (const { module: namespace, name, kind } of WebAssembly.Module.imports(module)) {
		if (namespace === 'wasi_snapshot_preview1' && kind === 'function' && !(name in system)) {
			system[name] = () => ERRNO_NOSYS;
		}
	}

	const imports: WebAssembly.Imports = {
		wasi_snapshot_preview1: system,
		studio: {
			ask: (question: number) => holder.answer?.(question) ?? 0,
			face(weight: number, italic: number, length: number) {
				const font = fonts[faceName(weight, italic !== 0)];

				if (!font) {
					return 0;
				}

				const { studio_alloc: alloc } = holder.exports as Exports;
				const pointer = alloc(font.length);

				new Uint8Array(memory().buffer, pointer, font.length).set(font);
				new DataView(memory().buffer).setUint32(length, font.length, true);

				return pointer;
			},
		},
	};
	const instance = await WebAssembly.instantiate(module, imports);

	if (!isExports(instance.exports)) {
		throw new Error('preview.wasm is missing its studio exports');
	}

	const ready: Exports = instance.exports;

	holder.exports = ready;

	if (shim) {
		shim.initialize({ exports: ready });
	} else {
		ready._initialize();
	}

	if (resume && shim) {
		restoreMemory(ready.memory, resume.memory);
		restoreFds(shim, resume);
	}

	const encoder = new TextEncoder();
	const decoder = new TextDecoder();

	function cString(text: string) {
		const encoded = encoder.encode(text);
		const pointer = ready.studio_alloc(encoded.length + 1);
		const target = new Uint8Array(ready.memory.buffer, pointer, encoded.length + 1);

		target.set(encoded);
		target[encoded.length] = 0;

		return { pointer, size: encoded.length + 1 };
	}

	function readCString(pointer: number) {
		const all = new Uint8Array(ready.memory.buffer);
		let end = pointer;

		while (all[end] !== 0) end += 1;

		return decoder.decode(all.subarray(pointer, end));
	}

	holder.answer = (question) =>
		cString(JSON.stringify(ask(JSON.parse(readCString(question)) as JsonValue))).pointer;

	function call(entry: 'studio_test' | 'studio_tool', first: string, second: string) {
		const strings = [cString(first), cString(second)];
		const answered = readCString(ready[entry](strings[0].pointer, strings[1].pointer));

		for (const { pointer, size } of strings) ready.studio_free(pointer, size);

		return answered;
	}

	return {
		capture: () => ({
			memory: new Uint8Array(ready.memory.buffer).slice(),
			fds: shim ? [...shim.fds] : [],
		}),
		test: (harness, source) => call('studio_test', harness, source),
		reply: (name, input) => call('studio_tool', name, input),
		tool: (name, input) => unwrap(call('studio_tool', name, toolText(input))),
		answer: (name, input) => unwrap<JsonValue>(call('studio_tool', name, input)),
		loadScreen<T>(name: string, bytes: Uint8Array): T {
			if (!ready.studio_load_screen) {
				throw new Error('This engine build cannot load captured screens.');
			}

			const label = cString(name);
			const pointer = ready.studio_alloc(bytes.length);

			new Uint8Array(ready.memory.buffer, pointer, bytes.length).set(bytes);

			const answered = readCString(
				ready.studio_load_screen(label.pointer, pointer, bytes.length),
			);

			ready.studio_free(pointer, bytes.length);
			ready.studio_free(label.pointer, label.size);

			return unwrap<T>(answered);
		},
	};
}
