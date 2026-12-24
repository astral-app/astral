import { readdir } from 'node:fs/promises';
import { join } from 'node:path';

type Exports = {
	memory: WebAssembly.Memory;
	pluto_alloc: (length: number) => number;
	pluto_free: (pointer: number, length: number) => void;
	pluto_run: (pointer: number, length: number) => bigint;
};

const wasmPath = Bun.argv[2] ?? 'target/wasm32-unknown-unknown/release/astral_pluto_vm.wasm';
const scriptsDirectory = join(import.meta.dir, 'scripts');
const module = await WebAssembly.compile(await Bun.file(wasmPath).arrayBuffer());
const imports = WebAssembly.Module.imports(module);

if (imports.length > 0) {
	console.error(`the module imports ${imports.map((entry) => `${entry.module}.${entry.name}`).join(', ')}`);
	process.exit(1);
}

async function run(source: Uint8Array): Promise<string> {
	const instance = await WebAssembly.instantiate(module, {});
	const exports = instance.exports as unknown as Exports;
	const pointer = exports.pluto_alloc(source.length);
	new Uint8Array(exports.memory.buffer, pointer, source.length).set(source);
	const packed = BigInt.asUintN(64, exports.pluto_run(pointer, source.length));
	const outputPointer = Number(packed >> 32n);
	const outputLength = Number(packed & 0xffffffffn);
	const output = new TextDecoder().decode(new Uint8Array(exports.memory.buffer, outputPointer, outputLength));
	exports.pluto_free(outputPointer, outputLength);
	return output;
}

const scripts = (await readdir(scriptsDirectory)).filter((name) => name.endsWith('.pluto')).sort();
let failures = 0;

for (const name of scripts) {
	const source = new Uint8Array(await Bun.file(join(scriptsDirectory, name)).arrayBuffer());
	const expected = await Bun.file(join(scriptsDirectory, name.replace(/\.pluto$/, '.expected'))).text();
	const output = await run(source);

	if (output === expected.replaceAll(`${name}:`, 'pluto:')) {
		console.log(`${name}: matches C Pluto`);
		continue;
	}

	failures += 1;
	const wanted = expected.replaceAll(`${name}:`, 'pluto:').split('\n');
	const given = output.split('\n');
	const line = given.findIndex((text, index) => text !== wanted[index]);
	console.error(`${name}: differs from C Pluto at line ${line + 1}: "${given[line]}", not "${wanted[line]}"`);
}

process.exit(failures > 0 ? 1 : 0);
