import { ConsoleStdout, Directory, File, OpenFile, PreopenDirectory, WASI } from "@bjorn3/browser_wasi_shim";

const ERRNO_SUCCESS = 0;
const ERRNO_BADF = 8;
const ERRNO_NOSYS = 52;
const STDOUT = 1;
const STDERR = 2;
const NANOSECONDS_PER_MILLISECOND = 1_000_000n;

type Exports = {
	memory: WebAssembly.Memory;
	_initialize(): void;
	playground_alloc(size: number): number;
	playground_free(pointer: number, size: number): void;
	playground_run(harness: number, source: number): number;
	playground_tool(name: number, input: number): number;
	playground_load_screen?(name: number, bytes: number, length: number): number;
};

type Reply = { value: unknown } | { error: string };

function unwrap<T>(text: string): T {
	const reply = JSON.parse(text) as Reply;
	if ("error" in reply) throw new Error(reply.error);
	return reply.value as T;
}

export type Pluto = {
	run(harness: string, source: string): string;
	tool<T>(name: string, input: string): T;
	loadScreen<T>(name: string, bytes: Uint8Array): T;
};

class Exit extends Error {
	constructor(readonly code: number) {
		super(`exited with ${code}`);
	}
}

function wasi(memory: () => WebAssembly.Memory, print: (line: string) => void) {
	const view = () => new DataView(memory().buffer);
	const bytes = () => new Uint8Array(memory().buffer);
	const decoder = new TextDecoder();
	const pending: Record<number, string> = { [STDOUT]: "", [STDERR]: "" };
	const flush = (fd: number, text: string) => {
		const lines = (pending[fd] + text).split("\n");
		pending[fd] = lines.pop() ?? "";
		for (const line of lines) print(line);
	};
	return {
		fd_write(fd: number, iovs: number, count: number, written: number) {
			if (fd !== STDOUT && fd !== STDERR) return ERRNO_BADF;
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
		clock_time_get(_clock: number, _precision: bigint, out: number) {
			const now = BigInt(Math.round(performance.timeOrigin + performance.now()));
			view().setBigUint64(out, now * NANOSECONDS_PER_MILLISECOND, true);
			return ERRNO_SUCCESS;
		},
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

function fileSystem(root: Directory, printErr: (line: string) => void) {
	const output = ConsoleStdout.lineBuffered(printErr);
	return new WASI([], [], [new OpenFile(new File([])), output, output, new PreopenDirectory("/", root.contents)]);
}

export async function createPluto(module: WebAssembly.Module, printErr: (line: string) => void, root?: Directory): Promise<Pluto> {
	let exports: Exports | undefined;
	const memory = () => (exports as Exports).memory;
	const shim = root ? fileSystem(root, printErr) : undefined;
	const system: Record<string, unknown> = shim ? { ...shim.wasiImport } : wasi(memory, printErr);
	for (const { module: namespace, name, kind } of WebAssembly.Module.imports(module)) {
		if (namespace === "wasi_snapshot_preview1" && kind === "function" && !(name in system)) system[name] = () => ERRNO_NOSYS;
	}
	const instance = await WebAssembly.instantiate(module, { wasi_snapshot_preview1: system } as WebAssembly.Imports);
	const ready = instance.exports as unknown as Exports;
	exports = ready;
	if (shim) shim.initialize(instance as { exports: { memory: WebAssembly.Memory; _initialize?: () => unknown } });
	else ready._initialize();
	const encoder = new TextEncoder();
	const decoder = new TextDecoder();

	function cString(text: string) {
		const encoded = encoder.encode(text);
		const pointer = ready.playground_alloc(encoded.length + 1);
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

	function call(entry: (first: number, second: number) => number, first: string, second: string) {
		const strings = [cString(first), cString(second)];
		try {
			return readCString(entry(strings[0].pointer, strings[1].pointer));
		} finally {
			for (const { pointer, size } of strings) ready.playground_free(pointer, size);
		}
	}

	return {
		run: (harness, source) => call(ready.playground_run, harness, source),
		tool<T>(name: string, input: string): T {
			return unwrap<T>(call(ready.playground_tool, name, input));
		},
		loadScreen<T>(name: string, bytes: Uint8Array): T {
			const load = ready.playground_load_screen;
			if (!load) throw new Error("This engine build cannot load captured screens.");
			const label = cString(name);
			const pointer = ready.playground_alloc(bytes.length);
			try {
				new Uint8Array(ready.memory.buffer, pointer, bytes.length).set(bytes);
				return unwrap<T>(readCString(load(label.pointer, pointer, bytes.length)));
			} finally {
				ready.playground_free(pointer, bytes.length);
				ready.playground_free(label.pointer, label.size);
			}
		},
	};
}
