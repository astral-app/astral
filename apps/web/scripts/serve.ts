import { join } from 'node:path';

import { ISOLATED_PAGE_HEADERS, ISOLATED_SCRIPT_HEADERS, isIsolatedPage } from '../build/isolation';
import { encodedFile } from './encoded-file';

const HOST = process.env.HOST || '127.0.0.1';
const PORT = Number(process.env.PORT || 3200);
const dist = join(import.meta.dirname, '..', 'dist');
const { default: server } = await import(join(dist, 'server', 'server.js'));

// Vite content-hashes everything under assets/, so a URL there never changes content.
const IMMUTABLE = {
	'cache-control': 'public, max-age=31536000, immutable',
	...ISOLATED_SCRIPT_HEADERS,
};
// Pages name the hashed assets of the build they came from, so a browser rechecks them instead of reusing a stale one.
const REVALIDATE = { 'cache-control': 'no-cache' };
const SERVICE_WORKER = 'studio-service-worker.js';
const DEPLOY_HEALTH_ROUTE = '/api/auth/ok';
const COMPRESSED = '.br';
const MOVED = [
	'release.json',
	'app-repo-slim.json',
	'app-repo-daily.json',
	'app-repo-daily-slim.json',
];
const routes: Record<string, Bun.BunFile | Response | ((request: Request) => Response)> = {
	[DEPLOY_HEALTH_ROUTE]: () => Response.json({ ok: true }),
};

for (const name of MOVED) {
	routes[`/${name}`] = () => Response.redirect(`/repo/${name}`, 302);
}

const paths = new Set(await Array.fromAsync(new Bun.Glob('**/*').scan(join(dist, 'client'))));

for (const path of paths) {
	if (path.endsWith(COMPRESSED)) {
		continue;
	}

	const file = Bun.file(join(dist, 'client', path));
	const route = `/${path}`;

	if (paths.has(`${path}${COMPRESSED}`)) {
		const compressed = Bun.file(join(dist, 'client', `${path}${COMPRESSED}`));
		const headers = path.startsWith('assets/') ? IMMUTABLE : {};

		routes[route] = (request) => encodedFile(request, file, compressed, headers);
	} else if (path.startsWith('assets/')) {
		routes[route] = new Response(file, { headers: IMMUTABLE });
	} else if (path === SERVICE_WORKER) {
		routes[route] = new Response(file, { headers: REVALIDATE });
	} else if (path.endsWith('.html')) {
		const headers = isIsolatedPage(route)
			? { ...REVALIDATE, ...ISOLATED_PAGE_HEADERS }
			: REVALIDATE;

		// A handler, not a static Response, so a rebuild's page is read from disk on each request.
		routes[route] = () => new Response(file, { headers });
	} else {
		routes[route] = file;
	}

	// Prerendered pages are `<page>/index.html`; serve them at `<page>` and `<page>/` too.
	if (path === 'index.html' || path.endsWith('/index.html')) {
		const page = route.slice(0, -'index.html'.length);

		routes[page] = routes[route];

		if (page !== '/') {
			routes[page.slice(0, -1)] = routes[route];
		}
	}
}

/**
 * Serves an asset written after startup, so pages from a rebuild still load before the restart picks them up.
 * @param request The request no route matched.
 * @returns The asset, or the app's own response.
 */
async function fallback(request: Request): Promise<Response> {
	const { pathname } = new URL(request.url);

	if (pathname.startsWith('/assets/') && !pathname.includes('..')) {
		const file = Bun.file(join(dist, 'client', pathname));

		if (await file.exists()) {
			return new Response(file, { headers: IMMUTABLE });
		}
	}

	return server.fetch(request);
}

Bun.serve({
	hostname: HOST,
	port: PORT,
	routes,
	fetch: fallback,
});

console.log(`Serving ${Object.keys(routes).length} files on ${HOST}:${PORT}.`);
