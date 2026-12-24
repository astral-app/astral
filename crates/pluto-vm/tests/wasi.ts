import { WASI } from 'node:wasi';

const [path, ...options] = Bun.argv.slice(2);

if (!path) {
	console.error('usage: bun wasi.ts <test.wasm> [options]');
	process.exit(1);
}

const wasi = new WASI({
	version: 'preview1',
	args: [path, ...options],
	env: process.env,
	preopens: { '/': '/' },
});
const module = await WebAssembly.compile(await Bun.file(path).arrayBuffer());
const instance = await WebAssembly.instantiate(module, { wasi_snapshot_preview1: wasi.wasiImport });

try {
	process.exitCode = Number(wasi.start(instance) ?? 0);
} catch (problem) {
	console.error(`${path} stopped: ${problem}`);
	process.exit(1);
}
