import { createFileRoute, redirect } from '@tanstack/solid-router';

export const Route = createFileRoute('/docs/')({
	beforeLoad: () => {
		throw redirect({
			to: '/docs/$section/$slug',
			params: { section: 'user', slug: 'overview' },
		});
	},
});
