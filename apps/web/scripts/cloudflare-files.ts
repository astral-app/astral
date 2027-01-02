import { join } from 'node:path';

import { headersFile, redirectsFile, slashlessCopy } from '../build/cloudflare';
import { securityText } from '../build/security';
import { isBroken, robots, sitemap } from '../build/sitemap';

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

for (const page of ['index.html', ...pages]) {
	if (isBroken(await Bun.file(join(client, page)).text())) {
		throw new Error(`${page} failed to draw. Open it with "vite dev" to see why.`);
	}
}

const studioPages = await Promise.all(
	pages
		.filter((page) => page.startsWith('studio/'))
		.map((page) => Bun.file(join(client, page)).text()),
);

if (studioPages.length === 0) {
	throw new Error('The build has no studio page.');
}

await Promise.all([
	Bun.write(join(client, '_headers'), headersFile(studioPages)),
	Bun.write(join(client, '_redirects'), redirectsFile()),
	Bun.write(join(client, 'sitemap.xml'), sitemap(SITE, ['index.html', ...pages])),
	Bun.write(join(client, 'robots.txt'), robots(SITE)),
	Bun.write(join(client, '.well-known', 'security.txt'), securityText(new Date())),
	...PARTS.map(writeMissingPage),
	...pages.map((page) =>
		Bun.write(join(client, slashlessCopy(page) ?? page), Bun.file(join(client, page))),
	),
]);

console.log(`Wrote ${pages.length} page copies for Cloudflare.`);
