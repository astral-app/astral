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
};

type Reply = { value: unknown } | { error: string };

export type Pluto = {
	run(harness: string, source: string): string;
	tool<T>(name: string, input: string): T;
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

function isExports(value: WebAssembly.Exports): value is WebAssembly.Exports & Exports {
	return value.memory instanceof WebAssembly.Memory && typeof value.playground_run === 'function';
}

/**
 * Loads the Pluto wasm build and wraps its two entry points.
 * @param url Where pluto.wasm is served.
 * @param printErr Receives each line Pluto prints.
 * @returns The engine.
 */
export async function createPluto(url: string, printErr: (line: string) => void): Promise<Pluto> {
	const holder: { exports?: Exports } = {};
	const imports = {
		wasi_snapshot_preview1: wasi(() => (holder.exports as Exports).memory, printErr),
	};
	const { instance } = await WebAssembly.instantiateStreaming(fetch(url), imports);

	if (!isExports(instance.exports)) {
		throw new Error('pluto.wasm is missing its playground exports');
	}

	const ready: Exports = instance.exports;

	holder.exports = ready;
	ready._initialize();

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

	function call(entry: 'playground_run' | 'playground_tool', first: string, second: string) {
		const strings = [cString(first), cString(second)];

		try {
			return readCString(ready[entry](strings[0].pointer, strings[1].pointer));
		} finally {
			for (const { pointer, size } of strings) ready.playground_free(pointer, size);
		}
	}

	return {
		run: (harness, source) => call('playground_run', harness, source),
		tool<T>(name: string, input: string): T {
			const reply = JSON.parse(call('playground_tool', name, input)) as Reply;

			if ('error' in reply) {
				throw new Error(reply.error);
			}

			return reply.value as T;
		},
	};
}
