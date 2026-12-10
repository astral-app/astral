import '~/landing/landing.css';

import { createFileRoute } from '@tanstack/solid-router';

import { InstallBand } from '~/landing/install';
import { PluginShelf } from '~/landing/plugins';
import { Features } from '~/landing/features';
import { DevBand } from '~/landing/devband';
import { Hero } from '~/landing/hero';

export const Route = createFileRoute('/')({
	head: () => ({ meta: [{ title: 'astral' }] }),
	component: Landing,
});

function Landing() {
	return (
		<>
			<Hero />
			<Features />
			<PluginShelf />
			<InstallBand />
			<DevBand />
		</>
	);
}
