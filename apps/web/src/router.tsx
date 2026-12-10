import { createRouter } from '@tanstack/solid-router';

import { NotFound } from '~/site/empty-state';

import { routeTree } from './routeTree.gen';

/**
 * The site's router.
 * @returns A router over the generated route tree.
 */
export function getRouter() {
	return createRouter({
		routeTree,
		scrollRestoration: true,
		// A new page opens at its top (or its #heading) at once; gliding there reads as lag.
		scrollRestorationBehavior: 'instant',
		defaultPreload: 'intent',
		defaultNotFoundComponent: NotFound,
	});
}
