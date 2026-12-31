import { join } from 'node:path';

import { headersFile, redirectsFile, slashlessCopy } from '../build/cloudflare';

const SITE = 'https://astral.llc';
const MISSING = '404.html';
// Cloudflare answers with the closest 404 page above an address, and these parts of the site have their own.
const PARTS = ['', 'addons/', 'docs/'];

const dist = process.env.DIST || join(import.meta.dirname, '..', 'dist');
const client = join(dist, 'client');
const { default: server } = (await import(join(dist, 'server', 'server.js'))) as {
	default: { fetch: (request: Request) => Promise<Response> };
};

async function writeMissingPage(part: string) {
	const answer = await server.fetch(new Request(`${SITE}/${part}404`));

	if (answer.status !== 404) {
		throw new Error(`/${part}404 answered ${answer.status}`);
	}

	await Bun.write(join(client, part, MISSING), answer);
}

const pages = await Array.fromAsync(new Bun.Glob('*/**/index.html').scan({ cwd: client }));

await Promise.all([
	Bun.write(join(client, '_headers'), headersFile()),
	Bun.write(join(client, '_redirects'), redirectsFile()),
	...PARTS.map(writeMissingPage),
	...pages.map((page) =>
		Bun.write(join(client, slashlessCopy(page) ?? page), Bun.file(join(client, page))),
	),
]);

console.log(`Wrote ${pages.length} page copies for Cloudflare.`);
