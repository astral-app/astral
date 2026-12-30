import { afterEach, expect, test } from 'bun:test';
import { mkdtemp, readdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { brotliCompressSync } from 'node:zlib';

import {
	dictionaryCompressed,
	differenceName,
	enginesToKeep,
	writeEngineDifferences,
} from '../build/engine-differences';

const SITE = 'https://astral.test';
const HEADER_LENGTH = 40;
const realFetch = globalThis.fetch;
const old = Buffer.from(Array.from({ length: 50_000 }, (_, at) => (at * at) % 251));
const next = Buffer.concat([old, Buffer.from('a little more')]);
const hash = new Bun.CryptoHasher('sha256').update(old).digest('hex');
let folder = '';

function serve(files: Record<string, BodyInit>) {
	globalThis.fetch = (async (url: string) => {
		const file = files[url.slice(SITE.length)];

		return new Response(file, { status: file === undefined ? 404 : 200 });
	}) as typeof fetch;
}

async function build(engine: string): Promise<string> {
	folder = await mkdtemp(join(tmpdir(), 'engines-'));
	await Bun.write(join(folder, 'assets', engine), next);

	return join(folder, 'assets');
}

afterEach(async () => {
	globalThis.fetch = realFetch;
	await rm(folder, { recursive: true, force: true });
});

test('the newest engines and the last of each earlier day are kept', () => {
	const engines = ['24T18', '24T17', '24T16', '23T20', '23T09', '22T12', '21T12'].map((hour) => ({
		name: `preview-${hour}.wasm`,
		published: `2026-12-${hour}:00:00.000Z`,
	}));

	expect(enginesToKeep(engines).map(({ name }) => name)).toEqual([
		'preview-24T18.wasm',
		'preview-24T17.wasm',
		'preview-23T20.wasm',
		'preview-22T12.wasm',
	]);
});

test('a difference turns the published engine into the new one', async () => {
	const assets = await build('preview-New.wasm');

	serve({
		'/studio-offline.json': JSON.stringify({ core: ['/assets/preview-Old.wasm'], extra: [] }),
		'/assets/preview-Old.wasm.br': brotliCompressSync(old),
	});
	const sizes = await writeEngineDifferences(folder, SITE);
	const made = await Bun.file(join(assets, differenceName('preview-New.wasm', hash))).bytes();

	expect(sizes['preview-Old.wasm']).toBe(made.length);
	expect(made.length).toBeLessThan(200);
	expect(Buffer.from(made.slice(8, HEADER_LENGTH)).toString('hex')).toBe(hash);

	await Bun.write(join(folder, 'old'), old);
	await Bun.write(join(folder, 'frame.zst'), made.slice(HEADER_LENGTH));
	await Bun.$`zstd -q -d --patch-from=${join(folder, 'old')} ${join(folder, 'frame.zst')} -o ${join(folder, 'whole')}`;
	expect(Buffer.from(await Bun.file(join(folder, 'whole')).bytes()).equals(next)).toBe(true);

	const listed = (await Bun.file(join(folder, 'studio-engines.json')).json()) as object[];
	expect(listed.map((engine) => (engine as { name: string }).name)).toEqual([
		'preview-New.wasm',
		'preview-Old.wasm',
	]);
	expect(await readdir(assets)).toContain('preview-Old.wasm.br');
});

test('a difference the site already has is taken over when it leads to the new engine', async () => {
	const address = `/assets/${differenceName('preview-New.wasm', hash)}`;
	const site = {
		'/studio-engines.json': JSON.stringify([
			{ name: 'preview-Old.wasm', published: '2026-12-24T12:00:00.000Z' },
		]),
		'/assets/preview-Old.wasm.br': brotliCompressSync(old),
	};
	const assets = await build('preview-New.wasm');
	const made = () => Bun.file(join(assets, basename(address))).bytes();

	await Bun.write(join(folder, 'old'), old);
	await Bun.$`zstd -q -1 --patch-from=${join(folder, 'old')} ${join(assets, 'preview-New.wasm')} -o ${join(folder, 'quick.zst')}`;
	const published = dictionaryCompressed(old, await Bun.file(join(folder, 'quick.zst')).bytes());

	serve({ ...site, [address]: published });
	await writeEngineDifferences(folder, SITE);
	expect(await made()).toEqual(new Uint8Array(published));

	const broken = Buffer.concat([published.subarray(0, HEADER_LENGTH), Buffer.from('broken')]);

	serve({ ...site, [address]: broken });
	await writeEngineDifferences(folder, SITE);
	expect(await made()).not.toEqual(new Uint8Array(broken));
	expect((await made()).length).toBeGreaterThan(HEADER_LENGTH);
});

test('an engine the site lost is left out, and the build still lists itself', async () => {
	const assets = await build('preview-New.wasm');

	serve({
		'/studio-engines.json': JSON.stringify([
			{ name: 'preview-Gone.wasm', published: '2026-12-24T12:00:00.000Z' },
			{ name: '../secret', published: '2026-12-24T12:00:00.000Z' },
		]),
	});

	expect(await writeEngineDifferences(folder, SITE)).toEqual({});
	expect(await readdir(assets)).toEqual(['preview-New.wasm']);
	expect(await Bun.file(join(folder, 'studio-engines.json')).json()).toHaveLength(1);
});
