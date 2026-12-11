import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { WASI } from 'node:wasi';

const SERVER_FILE = join(__dirname, '..', 'server', 'astral-lsp.wasm');

async function serve() {
	const wasi = new WASI({
		version: 'preview1',
		args: ['astral-lsp'],
		env: {},
		returnOnExit: true,
	});
	const module = await WebAssembly.compile(await readFile(SERVER_FILE));
	const instance = await WebAssembly.instantiate(module, {
		wasi_snapshot_preview1: wasi.wasiImport,
	});

	process.exitCode = wasi.start(instance);
}

void serve();
