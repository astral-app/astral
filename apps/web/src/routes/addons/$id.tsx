import '~/addons/addons.css';
import '~/addons/addon-page.css';

import { Link, createFileRoute, notFound } from '@tanstack/solid-router';
import { For } from 'solid-js';

import { findAddon } from '~/addons/catalog';
import { AddonPage } from '~/addons/page';

export const Route = createFileRoute('/addons/$id')({
	loader: ({ params }) => {
		const addon = findAddon(params.id);

		if (!addon) {
			throw notFound();
		}

		return { name: addon.name, description: addon.description };
	},
	head: ({ loaderData }) => ({
		meta: loaderData
			? [
					{ title: `${loaderData.name} · astral` },
					{ name: 'description', content: loaderData.description },
				]
			: [{ title: 'Addon not found · astral' }],
	}),
	component: Addon,
	notFoundComponent: () => (
		<div class='wrap listing-empty addon-missing'>
			<h1>Addon not found</h1>
			<p>This addon doesn't exist, or has left the catalog.</p>
			<Link to='/addons/plugins' data-variant='primary'>
				Browse plugins
			</Link>
		</div>
	),
});

function Addon() {
	const params = Route.useParams();
	const addon = () => findAddon(params().id);

	// Keyed on the addon, so its page (and every entrance animation) starts over on navigation.
	return <For each={addon() ? [addon()!] : []}>{(current) => <AddonPage addon={current} />}</For>;
}
