import { createFileRoute } from '@tanstack/solid-router';

import { InstallPage } from '~/install/page';

export const Route = createFileRoute('/install')({
	head: () => ({
		meta: [
			{ title: 'astral ~ install' },
			{
				name: 'description',
				content: 'Get astral for iOS and Android: every package and source.',
			},
		],
		links: [{ rel: 'manifest', href: '/install.webmanifest' }],
	}),
	component: InstallPage,
});
