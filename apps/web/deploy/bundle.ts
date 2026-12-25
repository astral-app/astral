import { mkdir, mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { $ } from 'bun';

const ATTEMPTS = 90;
const PAUSE_MS = 10_000;
const BUNDLES = 'https://api.astral.llc/v1/website';
const root = resolve(import.meta.dir, '../../..');

async function inputsDigest() {
	const listed = await Bun.file(join(root, 'apps/web/deploy-ignore')).text();
	const ignored = listed
		.split('\n')
		.filter((path) => path && !path.startsWith('#'))
		.map((path) => `:(exclude)${path}`);
	const files =
		await $`git -c safe.directory=${root} -C ${root} ls-files --stage -- . ${ignored}`.arrayBuffer();

	return new Bun.CryptoHasher('sha256').update(files).digest('hex');
}

async function unpack(answer: Response, output: string) {
	const work = await mkdtemp(join(tmpdir(), 'astral-website-'));
	const archive = join(work, 'website.tar.zst');

	try {
		await Bun.write(archive, answer);
		await mkdir(output, { recursive: true });
		await $`tar --zstd -xf ${archive} -C ${output}`;
	} finally {
		await rm(work, { recursive: true });
	}
}

async function fetchBundle(output: string) {
	const address = `${BUNDLES}/${await inputsDigest()}.tar.zst`;

	for (let attempt = 0; attempt < ATTEMPTS; attempt += 1) {
		const answer = await fetch(address).catch(() => undefined);

		if (answer?.ok) {
			await unpack(answer, output);
			console.log(`Using the bundle CI built: ${address}`);
			return;
		}

		await Bun.sleep(PAUSE_MS);
	}

	throw new Error(`CI has no bundle at ${address}`);
}

const [command, output] = Bun.argv.slice(2);

if (command === 'digest') {
	console.log(await inputsDigest());
} else if (command === 'fetch' && output) {
	await fetchBundle(output);
} else {
	throw new Error('usage: bun apps/web/deploy/bundle.ts <digest | fetch <directory>>');
}
