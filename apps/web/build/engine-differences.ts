import { createHash } from 'node:crypto';
import { mkdtemp, readdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { brotliDecompressSync } from 'node:zlib';

import type { StudioFiles } from './studio-files';

const ENGINE_LIST = 'studio-engines.json';
const OFFLINE_LIST = 'studio-offline.json';
const ENGINE = /^preview-[\w-]+\.wasm$/;
const NEWEST_KEPT = 2;
const DAYS_KEPT = 2;
const DAY_LENGTH = 'YYYY-MM-DD'.length;
const LEVEL = '-19';
const DCZ_MAGIC = [0x5e, 0x2a, 0x4d, 0x18, 0x20, 0, 0, 0];

/** An engine the site still has, and when it was first published. */
export type KeptEngine = { name: string; published: string };

function isKeptEngine(value: unknown): value is KeptEngine {
	const { name, published } = Object(value) as Partial<Record<keyof KeptEngine, unknown>>;

	return (
		typeof name === 'string' &&
		ENGINE.test(name) &&
		typeof published === 'string' &&
		!Number.isNaN(Date.parse(published))
	);
}

/**
 * Names the file that turns one engine into another.
 * @param engine The new engine's file name.
 * @param dictionary The old engine's SHA-256, in hex.
 * @returns The file name.
 */
export function differenceName(engine: string, dictionary: string): string {
	return `${engine}.${dictionary}.dcz`;
}

/**
 * Picks the engines worth a difference: the newest ones, and the last one of each day before them.
 * @param engines Every known engine, newest first.
 * @returns The engines to keep, newest first.
 */
export function enginesToKeep(engines: KeptEngine[]): KeptEngine[] {
	const newest = engines.slice(0, NEWEST_KEPT);
	const days = new Set(newest.map(({ published }) => published.slice(0, DAY_LENGTH)));
	const older = engines.slice(NEWEST_KEPT).filter(({ published }) => {
		const day = published.slice(0, DAY_LENGTH);
		const isLast = !days.has(day);

		days.add(day);

		return isLast;
	});

	return [...newest, ...older.slice(0, DAYS_KEPT)];
}

/**
 * Wraps a Zstandard frame the way browsers expect it, with the hash of the file it builds on.
 * @param dictionary The file the frame builds on.
 * @param frame The frame.
 * @returns The answer's body.
 */
export function dictionaryCompressed(dictionary: Uint8Array, frame: Uint8Array): Uint8Array {
	const hash = createHash('sha256').update(dictionary).digest();

	return Buffer.concat([Buffer.from(DCZ_MAGIC), hash, frame]);
}

async function difference(from: Uint8Array, to: string, folder: string): Promise<Uint8Array> {
	const old = join(folder, 'old.wasm');
	const made = join(folder, 'difference.zst');

	await Bun.write(old, from);
	await Bun.$`zstd -q -f ${LEVEL} --patch-from=${old} ${to} -o ${made}`;

	return dictionaryCompressed(from, await Bun.file(made).bytes());
}

async function publishedEngines(site: string): Promise<KeptEngine[]> {
	const response = await fetch(`${site}/${ENGINE_LIST}`);

	if (response.ok) {
		const listed: unknown = await response.json();

		return Array.isArray(listed) ? listed.filter(isKeptEngine) : [];
	}

	const offline = await fetch(`${site}/${OFFLINE_LIST}`);
	const { core } = (await offline.json()) as StudioFiles;
	const name = core.map((url) => basename(url)).find((file) => ENGINE.test(file));

	return name ? [{ name, published: new Date().toISOString() }] : [];
}

async function compressedEngine(site: string, name: string): Promise<Uint8Array> {
	const response = await fetch(`${site}/assets/${name}.br`);

	if (!response.ok) {
		throw new Error(`${name} answered ${response.status}`);
	}

	return response.bytes();
}

/**
 * Writes what turns the last published engines into a new build's, so a returning browser downloads only the change.
 * @param client The folder of the new client build.
 * @param site The published site.
 * @returns The size of each difference by the engine it starts from.
 */
export async function writeEngineDifferences(
	client: string,
	site: string,
): Promise<Record<string, number>> {
	const assets = join(client, 'assets');
	const engine = (await readdir(assets)).find((name) => ENGINE.test(name));

	if (!engine) {
		throw new Error('The build has no engine.');
	}

	const published = await publishedEngines(site);
	const known = published.find(({ name }) => name === engine);
	const older = enginesToKeep(published.filter(({ name }) => name !== engine));
	const kept: KeptEngine[] = [known ?? { name: engine, published: new Date().toISOString() }];
	const sizes: Record<string, number> = {};
	const folder = await mkdtemp(join(tmpdir(), 'engine-differences-'));

	try {
		for (const old of older) {
			try {
				const compressed = await compressedEngine(site, old.name);
				const source = brotliDecompressSync(compressed);
				const made = await difference(source, join(assets, engine), folder);
				const hash = createHash('sha256').update(source).digest('hex');

				await Bun.write(join(assets, `${old.name}.br`), compressed);
				await Bun.write(join(assets, differenceName(engine, hash)), made);
				kept.push(old);
				sizes[old.name] = made.length;
			} catch (error) {
				console.warn(`Failed to write the difference from ${old.name}:`, error);
			}
		}
	} finally {
		await rm(folder, { recursive: true, force: true });
	}

	await Bun.write(join(client, ENGINE_LIST), JSON.stringify(kept));

	return sizes;
}
