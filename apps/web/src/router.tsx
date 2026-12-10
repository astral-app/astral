import { createRouter } from '@tanstack/solid-router';

import { NotFound } from '~/site/empty-state';

import { routeTree } from './routeTree.gen';

const reducedMotion =
	typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;

/**
 * The site's router.
 * @returns A router over the generated route tree.
 */
export function getRouter() {
	return createRouter({
		routeTree,
		scrollRestoration: true,
		// A new page glides up to its top (or to its #heading) instead of jumping, unless motion is reduced.
		scrollRestorationBehavior: reducedMotion ? 'auto' : 'smooth',
		defaultPreload: 'intent',
		defaultNotFoundComponent: NotFound,
	});
}
