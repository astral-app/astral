import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import type { Plugin } from 'vite';

import { studioOutput } from './studio-output.ts';

const repo = resolve(import.meta.dirname, '../../..');
const catalogPath = join(repo, 'packages', 'catalog', 'index.toml');
const virtualId = 'virtual:astral-addons';
const resolvedId = `\0${virtualId}`;
const countId = 'virtual:astral-addons/count';
const resolvedCountId = `\0${countId}`;
const remixId = 'virtual:astral-addons/remix';
const listingId = 'virtual:astral-addons/listing-wasm';
const resolvedListingId = `\0${listingId}`;
const resolvedRemixId = `\0${remixId}`;
const resolvedRemixFile = `${resolvedRemixId}/`;
const ASSET = /"asset:([^"]+)"/g;

const [command = 'cargo', ...first] = process.env.ASTRAL_CLI
	? [process.env.ASTRAL_CLI]
	: ['cargo', 'astral'];

/**
 * Reads data the website builds from out of `astral site`.
 * @param what Which data.
 * @returns The JSON it printed.
 */
export function site(
	what: 'addons' | 'remixes' | 'plugin-count' | 'release' | 'sideload-tools' | 'studio-manifest',
): string {
	return execFileSync(command, [...first, 'site', what], {
		cwd: repo,
		encoding: 'utf8',
		maxBuffer: 64 * 1024 * 1024,
		stdio: ['ignore', 'pipe', 'inherit'],
	}).trim();
}

function withAssetImports(data: string): string {
	const paths: string[] = [];
	const body = data.replace(ASSET, (_, path: string) => `a${paths.push(path) - 1}`);
	const imports = paths
		.map((path, index) => `import a${index} from ${JSON.stringify(path)};`)
		.join('\n');

	return `${imports}\nexport const addons = ${body};\n`;
}

type Remixes = Record<string, { kind: string; name: string; description?: string }>;

function remixLoaders(remixes: Remixes): string {
	const loaders = Object.keys(remixes).map(
		(id) => `${JSON.stringify(id)}: () => import(${JSON.stringify(`${remixId}/${id}`)})`,
	);

	const listed = Object.entries(remixes).map(([id, { kind, name, description }]) => ({
		id,
		kind,
		name,
		description,
	}));

	return `export const listed = ${JSON.stringify(listed)};\nexport const remixes = {\n${loaders.join(',\n')}\n};\n`;
}

/**
 * Serves the addon catalog as `virtual:astral-addons`, built by `astral site` from the signed catalog, each addon's files and its git history.
 * @returns The Vite plugin.
 */
export function astralAddons(): Plugin {
	let remixes: Remixes | undefined;

	function readRemixes(): Remixes {
		remixes ??= JSON.parse(site('remixes')) as Remixes;

		return remixes;
	}

	return {
		name: 'astral-addons',
		resolveId: (id) =>
			id === virtualId
				? resolvedId
				: id.startsWith(`${remixId}/`)
					? `\0${id}`
					: id === countId
						? resolvedCountId
						: id === remixId
							? resolvedRemixId
							: id === listingId
								? resolvedListingId
								: undefined,
		load(id) {
			if (id === resolvedCountId) {
				return `export const pluginCount = ${site('plugin-count')};\n`;
			}

			if (id === resolvedListingId) {
				const wasm = studioOutput('catalog.wasm', 'site-wasm');
				this.addWatchFile(wasm);

				return `export const listingWasm = ${JSON.stringify(readFileSync(wasm).toString('base64'))};\n`;
			}

			if (id === resolvedRemixId) {
				this.addWatchFile(catalogPath);

				return remixLoaders(readRemixes());
			}

			if (id.startsWith(resolvedRemixFile)) {
				const plugin = id.slice(resolvedRemixFile.length);

				return `export const remix = ${JSON.stringify(readRemixes()[plugin])};\n`;
			}

			if (id !== resolvedId) return;

			this.addWatchFile(catalogPath);

			return withAssetImports(site('addons'));
		},
	};
}

export const repoRoot = repo;
