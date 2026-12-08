const ERRNO_SUCCESS = 0;
const ERRNO_BADF = 8;
const ERRNO_NOSYS = 52;
const STDOUT = 1;
const STDERR = 2;
const NANOSECONDS_PER_MILLISECOND = 1_000_000n;

class Exit extends Error {
	constructor(code) {
		super(`exited with ${code}`);
		this.code = code;
	}
}

function wasi(memory, print) {
	const view = () => new DataView(memory().buffer);
	const bytes = () => new Uint8Array(memory().buffer);
	const decoder = new TextDecoder();
	const pending = { [STDOUT]: "", [STDERR]: "" };
	const flush = (fd, text) => {
		const lines = (pending[fd] + text).split("\n");
		pending[fd] = lines.pop();
		for (const line of lines) print(line);
	};
	return {
		fd_write(fd, iovs, count, written) {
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
		clock_time_get(_, __, out) {
			view().setBigUint64(out, BigInt(Math.round(performance.timeOrigin + performance.now())) * NANOSECONDS_PER_MILLISECOND, true);
			return ERRNO_SUCCESS;
		},
		random_get(pointer, length) {
			crypto.getRandomValues(bytes().subarray(pointer, pointer + length));
			return ERRNO_SUCCESS;
		},
		environ_sizes_get(count, size) {
			view().setUint32(count, 0, true);
			view().setUint32(size, 0, true);
			return ERRNO_SUCCESS;
		},
		environ_get: () => ERRNO_SUCCESS,
		fd_fdstat_get: (fd) => (fd <= STDERR ? ERRNO_SUCCESS : ERRNO_BADF),
		fd_prestat_get: () => ERRNO_BADF,
		fd_prestat_dir_name: () => ERRNO_BADF,
		fd_close: () => ERRNO_SUCCESS,
		fd_fdstat_set_flags: () => ERRNO_NOSYS,
		fd_read: () => ERRNO_NOSYS,
		fd_renumber: () => ERRNO_NOSYS,
		fd_seek: () => ERRNO_NOSYS,
		path_open: () => ERRNO_NOSYS,
		proc_exit(code) {
			throw new Exit(code);
		},
	};
}

export default async function createPluto({ printErr = console.warn, url = new URL("pluto.wasm", import.meta.url) } = {}) {
	let instance;
	const memory = () => instance.exports.memory;
	const imports = { wasi_snapshot_preview1: wasi(memory, printErr) };
	const response = fetch(url);
	({ instance } = WebAssembly.instantiateStreaming
		? await WebAssembly.instantiateStreaming(response, imports)
		: await WebAssembly.instantiate(await (await response).arrayBuffer(), imports));
	instance.exports._initialize();
	const encoder = new TextEncoder();
	const decoder = new TextDecoder();

	function cString(text) {
		const encoded = encoder.encode(text);
		const pointer = instance.exports.playground_alloc(encoded.length + 1);
		const target = new Uint8Array(memory().buffer, pointer, encoded.length + 1);
		target.set(encoded);
		target[encoded.length] = 0;
		return { pointer, size: encoded.length + 1 };
	}

	function readCString(pointer) {
		const all = new Uint8Array(memory().buffer);
		let end = pointer;
		while (all[end] !== 0) end += 1;
		return decoder.decode(all.subarray(pointer, end));
	}

	return {
		run(harness, source) {
			const strings = [cString(harness), cString(source)];
			try {
				return readCString(instance.exports.playground_run(strings[0].pointer, strings[1].pointer));
			} finally {
				for (const { pointer, size } of strings) instance.exports.playground_free(pointer, size);
			}
		},
		tool(name, input) {
			const strings = [cString(name), cString(input)];
			try {
				const reply = JSON.parse(readCString(instance.exports.playground_tool(strings[0].pointer, strings[1].pointer)));
				if ("error" in reply) throw new Error(reply.error);
				return reply.value;
			} finally {
				for (const { pointer, size } of strings) instance.exports.playground_free(pointer, size);
			}
		},
	};
}
