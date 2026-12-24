import { expect, test } from 'bun:test';

import { isPrecompressed } from '../build/precompress';

test('binaries, Lua and TOML get a Brotli copy', () => {
	for (const name of ['preview.wasm', 'icons.pack', 'flow.bin', 'astral.lua', 'dark.toml']) {
		expect(isPrecompressed(`assets/${name}`)).toBe(true);
	}
});

test('files Cloudflare compresses itself and finished copies get none', () => {
	for (const name of ['app.js', 'app.css', 'logo.svg', 'astral.lua.br', 'photo.png']) {
		expect(isPrecompressed(`assets/${name}`)).toBe(false);
	}
});
