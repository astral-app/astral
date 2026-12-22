import type { Plugin } from 'vite';

export const ISOLATED_PAGE_HEADERS = {
	'cross-origin-opener-policy': 'same-origin',
	'cross-origin-embedder-policy': 'credentialless',
};

export const ISOLATED_SCRIPT_HEADERS = {
	'cross-origin-embedder-policy': 'credentialless',
	'cross-origin-resource-policy': 'same-origin',
};

/**
 * Whether a page runs the studio, which needs cross-origin isolation for shared memory between its workers.
 * @param pathname The page's path.
 * @returns Whether to isolate it.
 */
export function isIsolatedPage(pathname: string): boolean {
	return pathname === '/studio' || pathname.startsWith('/studio/');
}

/**
 * Serves the studio cross-origin isolated in development, as the production server does.
 * @returns The Vite plugin.
 */
export function astralIsolation(): Plugin {
	return {
		name: 'astral-isolation',
		configureServer(server) {
			server.middlewares.use((request, response, next) => {
				const pathname = new URL(request.url ?? '/', 'http://localhost').pathname;
				const headers = isIsolatedPage(pathname)
					? ISOLATED_PAGE_HEADERS
					: ISOLATED_SCRIPT_HEADERS;

				for (const [name, value] of Object.entries(headers)) {
					response.setHeader(name, value);
				}

				next();
			});
		},
	};
}
