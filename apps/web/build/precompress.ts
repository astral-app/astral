import { createHash } from 'node:crypto';
import {
	existsSync,
	mkdirSync,
	readFileSync,
	readdirSync,
	rmSync,
	statSync,
	writeFileSync,
} from 'node:fs';
import { join } from 'node:path';
import { promisify } from 'node:util';
import { brotliCompress, constants } from 'node:zlib';
import type { Plugin } from 'vite';

import { repoRoot } from './addons.ts';

const CACHE = join(repoRoot, 'target', 'studio-brotli');
const PUBLIC_DIR = join(import.meta.dirname, '..', 'public');
const TEXTS = 'discord-strings';
const COMPRESSED = /\.(?:bin|lua|pack|toml|wasm)$/;
const compress = promisify(brotliCompress);

const running = new Map<string, Promise<void>>();

async function write(path: string, source: Uint8Array) {
	const compressed = await compress(source, {
		params: {
			[constants.BROTLI_PARAM_QUALITY]: constants.BROTLI_MAX_QUALITY,
			[constants.BROTLI_PARAM_LGWIN]: constants.BROTLI_MAX_WINDOW_BITS,
			[constants.BROTLI_PARAM_SIZE_HINT]: source.length,
		},
	});

	mkdirSync(CACHE, { recursive: true });
	writeFileSync(path, compressed);
}

async function brotli(source: Uint8Array): Promise<string> {
	const name = `${createHash('sha256').update(source).digest('hex')}.br`;
	const path = join(CACHE, name);

	if (!running.has(name) && !existsSync(path)) {
		running.set(name, write(path, source));
	}

	await running.get(name);

	return name;
}

/**
 * Starts compressing a file on another thread, so the site finds it done once the rest is built.
 * @param path The file.
 */
export function compressAhead(path: string) {
	brotli(readFileSync(path)).catch(() => undefined);
}

/**
 * How much a visitor downloads for a file the site sends as a Brotli copy.
 * @param path The file.
 * @returns The bytes of its copy.
 */
export async function compressedSize(path: string): Promise<number> {
	return statSync(join(CACHE, await brotli(readFileSync(path)))).size;
}

/**
 * Whether a built file is sent as a Brotli copy: large binaries, and text types Cloudflare does not compress.
 * @param name The file's name.
 * @returns True for the engine, packs, recorded screens and the Lua and TOML files.
 */
export function isPrecompressed(name: string): boolean {
	return COMPRESSED.test(name);
}

/**
 * Writes a Brotli copy at the highest level beside the engine, icon pack, recorded screens, Lua, TOML and language files,
 * which the server sends as they are. Copies are kept between builds, because the engine takes minutes to compress.
 * @returns The plugin.
 */
export function astralPrecompress(): Plugin {
	return {
		name: 'astral-precompress',
		apply: 'build',
		async generateBundle(_options, bundle) {
			if (this.environment.name !== 'client') {
				return;
			}

			mkdirSync(CACHE, { recursive: true });

			const texts = readdirSync(join(PUBLIC_DIR, TEXTS)).map((name) => `${TEXTS}/${name}`);
			const sources = new Map<string, Uint8Array>([
				...Object.values(bundle).flatMap((file): [string, Uint8Array][] =>
					file.type === 'asset' ? [[file.fileName, Buffer.from(file.source)]] : [],
				),
				...texts.map((name): [string, Uint8Array] => [
					name,
					readFileSync(join(PUBLIC_DIR, name)),
				]),
			]);
			const used = await Promise.all(
				[...sources]
					.filter(([name]) => isPrecompressed(name))
					.map(async ([name, source]) => {
						const copy = await brotli(source);

						this.emitFile({
							type: 'asset',
							fileName: `${name}.br`,
							source: readFileSync(join(CACHE, copy)),
						});

						return copy;
					}),
			);

			for (const outdated of readdirSync(CACHE).filter((name) => !used.includes(name))) {
				rmSync(join(CACHE, outdated));
			}
		},
	};
}
