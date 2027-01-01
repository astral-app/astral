import { join } from 'node:path';

import { MOVED } from '../build/cloudflare';
import { IMMUTABLE, REVALIDATE } from '../build/isolation';
import { SECURITY_HEADERS, pageHeaders } from '../build/security';
import { changedFile, encodedFile } from './encoded-file';

const HOST = process.env.HOST || '127.0.0.1';
const PORT = Number(process.env.PORT || 3200);
const dist = join(import.meta.dirname, '..', 'dist');
const { default: server } = await import(join(dist, 'server', 'server.js'));

const SERVICE_WORKER = 'studio-service-worker.js';
const DEPLOY_HEALTH_ROUTE = '/api/auth/ok';
const COMPRESSED = '.br';
const DIFFERENCE = /^(.+)\.([\da-f]{64})\.dcz$/;
const ENGINE = /^assets\/preview-[\w-]+\.wasm$/;
const ENGINES = '/assets/preview-*.wasm';
const routes: Record<
	string,
	Bun.BunFile | Response | ((request: Request) => Response | Promise<Response>)
> = {
	[DEPLOY_HEALTH_ROUTE]: () => Response.json({ ok: true }),
};

for (const { from, to } of MOVED) {
	routes[from] = () => Response.redirect(to, 302);
}

const paths = new Set(
	await Array.fromAsync(new Bun.Glob('**/*').scan({ cwd: join(dist, 'client'), dot: true })),
);

function differencesFor(path: string): Map<string, Bun.BunFile> {
	return new Map(
		[...paths].flatMap((name): [string, Bun.BunFile][] => {
			const [, target, from] = DIFFERENCE.exec(name) ?? [];

			return from && target === path ? [[from, Bun.file(join(dist, 'client', name))]] : [];
		}),
	);
}

for (const path of paths) {
	if (path.endsWith(COMPRESSED) || DIFFERENCE.test(path)) {
		continue;
	}

	const file = Bun.file(join(dist, 'client', path));
	const route = `/${path}`;

	if (paths.has(`${path}${COMPRESSED}`)) {
		const compressed = Bun.file(join(dist, 'client', `${path}${COMPRESSED}`));
		const headers = path.startsWith('assets/') ? IMMUTABLE : {};

		const whole = (request: Request) => encodedFile(request, file, compressed, headers);
		const differences = ENGINE.test(path) ? differencesFor(path) : undefined;

		routes[route] = differences
			? (request) => changedFile(request, differences, ENGINES, whole(request))
			: whole;
	} else if (path.startsWith('assets/')) {
		routes[route] = new Response(file, { headers: IMMUTABLE });
	} else if (path === SERVICE_WORKER) {
		routes[route] = new Response(file, { headers: { ...REVALIDATE, ...SECURITY_HEADERS } });
	} else if (path.endsWith('.html')) {
		// A handler, not a static Response, so a rebuild's page is read from disk on each request.
		routes[route] = async () => {
			const page = await file.text();

			return new Response(page, {
				headers: { 'content-type': 'text/html;charset=utf-8', ...pageHeaders(route, page) },
			});
		};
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

	const response: Response = await server.fetch(request);
	const headers = new Headers(response.headers);

	for (const [name, value] of Object.entries(SECURITY_HEADERS)) {
		headers.set(name, value);
	}

	return new Response(response.body, { status: response.status, headers });
}

Bun.serve({
	hostname: HOST,
	port: PORT,
	routes,
	fetch: fallback,
});

console.log(`Serving ${Object.keys(routes).length} files on ${HOST}:${PORT}.`);
