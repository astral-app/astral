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
const DCZ_HEADER_LENGTH = 40;

/** An engine the site still has, and when it was first published. */
export type KeptEngine = { name: string; published: string };

type WrittenDifference = { old: KeptEngine; size: number };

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

type Engines = { from: string; to: string; source: Uint8Array };

async function computedDifference({ from, to, source }: Engines): Promise<Uint8Array> {
	const made = `${from}.zst`;

	await Bun.$`zstd -q -f ${LEVEL} --patch-from=${from} ${to} -o ${made}`;

	return dictionaryCompressed(source, await Bun.file(made).bytes());
}

async function leadsTo({ from, to, source }: Engines, difference: Uint8Array): Promise<boolean> {
	const frame = `${from}.published.zst`;
	const result = `${from}.result`;
	const header = dictionaryCompressed(source, new Uint8Array());

	if (!header.every((byte, at) => difference[at] === byte)) {
		return false;
	}

	await Bun.write(frame, difference.subarray(DCZ_HEADER_LENGTH));
	const unpacked =
		await Bun.$`zstd -q -f -d --patch-from=${from} ${frame} -o ${result}`.nothrow();

	return (
		unpacked.exitCode === 0 &&
		Buffer.from(await Bun.file(result).bytes()).equals(await Bun.file(to).bytes())
	);
}

async function publishedDifference(address: string, engines: Engines): Promise<Uint8Array | null> {
	try {
		const response = await fetch(address);

		if (!response.ok) {
			return null;
		}

		const difference = await response.bytes();

		return (await leadsTo(engines, difference)) ? difference : null;
	} catch {
		return null;
	}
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

type NewBuild = { site: string; assets: string; engine: string; folder: string };

async function bringForward(
	old: KeptEngine,
	{ site, assets, engine, folder }: NewBuild,
): Promise<WrittenDifference | undefined> {
	try {
		const compressed = await compressedEngine(site, old.name);
		const source = brotliDecompressSync(compressed);
		const engines = { from: join(folder, old.name), source, to: join(assets, engine) };
		const name = differenceName(engine, createHash('sha256').update(source).digest('hex'));

		await Bun.write(engines.from, source);

		const difference =
			(await publishedDifference(`${site}/assets/${name}`, engines)) ??
			(await computedDifference(engines));

		await Bun.write(join(assets, `${old.name}.br`), compressed);
		await Bun.write(join(assets, name), difference);

		return { old, size: difference.length };
	} catch (error) {
		console.warn(`Failed to write the difference from ${old.name}:`, error);
	}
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
	const folder = await mkdtemp(join(tmpdir(), 'engine-differences-'));

	try {
		const written = (
			await Promise.all(
				older.map((old) => bringForward(old, { site, assets, engine, folder })),
			)
		).filter((made) => made !== undefined);
		const newest = known ?? { name: engine, published: new Date().toISOString() };

		await Bun.write(
			join(client, ENGINE_LIST),
			JSON.stringify([newest, ...written.map(({ old }) => old)]),
		);

		return Object.fromEntries(written.map(({ old, size }) => [old.name, size]));
	} finally {
		await rm(folder, { recursive: true, force: true });
	}
}
