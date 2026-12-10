import { join } from 'node:path';

import { parseEnv } from '~/server/env';

const env = parseEnv();
const dist = join(import.meta.dirname, '..', 'dist');
const { default: server } = await import(join(dist, 'server', 'server.js'));

// Vite content-hashes everything under assets/, so a URL there never changes content.
const IMMUTABLE = { 'cache-control': 'public, max-age=31536000, immutable' };
const routes: Record<string, Bun.BunFile | Response> = {};

for await (const path of new Bun.Glob('**/*').scan(join(dist, 'client'))) {
	const file = Bun.file(join(dist, 'client', path));
	const route = `/${path}`;

	routes[route] = path.startsWith('assets/') ? new Response(file, { headers: IMMUTABLE }) : file;

	// Prerendered pages are `<page>/index.html`; serve them at `<page>` and `<page>/` too.
	if (path === 'index.html' || path.endsWith('/index.html')) {
		const page = route.slice(0, -'index.html'.length);

		routes[page] = file;

		if (page !== '/') {
			routes[page.slice(0, -1)] = file;
		}
	}
}

Bun.serve({
	hostname: env.HOST,
	port: env.PORT,
	routes,
	fetch: (request: Request) => server.fetch(request),
});

console.log(`Serving ${Object.keys(routes).length} files and the API on ${env.HOST}:${env.PORT}.`);
