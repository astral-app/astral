import '~/addons/addons.css';
import '~/addons/addon-page.css';

import { Link, createFileRoute, notFound } from '@tanstack/solid-router';
import { For } from 'solid-js';

import { findAddon } from '~/addons/catalog';
import { AddonPage } from '~/addons/page';
import { EmptyState } from '~/site/empty-state';
import { GridIcon, PlugIcon } from '~/ui/icons';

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
					{ title: `${loaderData.name} ~ astral` },
					{ name: 'description', content: loaderData.description },
				]
			: [{ title: 'Addon not found ~ astral' }],
	}),
	component: Addon,
	notFoundComponent: () => (
		<div class='wrap not-found'>
			<EmptyState
				icon={<GridIcon />}
				heading='h1'
				title='Addon not found'
				actions={
					<Link to='/addons/plugins' data-variant='primary'>
						<PlugIcon />
						<span>Browse plugins</span>
					</Link>
				}
			>
				This addon doesn't exist, or has left the catalog.
			</EmptyState>
		</div>
	),
});

function Addon() {
	const params = Route.useParams();
	const addon = () => findAddon(params().id);

	// Keyed on the addon, so its page (and every entrance animation) starts over on navigation.
	return <For each={addon() ? [addon()!] : []}>{(current) => <AddonPage addon={current} />}</For>;
}
