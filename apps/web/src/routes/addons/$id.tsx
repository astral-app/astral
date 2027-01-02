import { Link, createFileRoute, notFound } from '@tanstack/solid-router';
import { For } from 'solid-js';

import { EmptyState } from '~/site/empty-state';
import { GridIcon, PlugIcon } from '~/ui/icons';
import { findAddon } from '~/addons/catalog';
import { AddonPage } from '~/addons/page';
import { linkPreview } from '~/site/link-preview';

export const Route = createFileRoute('/addons/$id')({
	loader: async ({ params }) => {
		const catalog = await import('~/addons/catalog');
		const addon = catalog.findAddon(params.id);

		if (!addon) {
			throw notFound();
		}

		const { addonEmbed } = await import('~/addons/embed');
		const { cardOf } = await import('~/addons/pictures');

		return {
			id: addon.id,
			name: addon.name,
			description: addon.description,
			card: cardOf(addon),
			embed: addonEmbed(addon),
		};
	},
	head: ({ loaderData }) => ({
		meta: loaderData
			? [
					{ title: `${loaderData.name} ~ astral` },
					{ name: 'description', content: loaderData.description },
					...linkPreview(loaderData.card, loaderData.name, loaderData.description),
				]
			: [{ title: 'Addon not found ~ astral' }],
		scripts: loaderData?.embed
			? [
					{
						id: 'discord:component-embed',
						type: 'application/json',
						children: loaderData.embed,
					},
				]
			: [],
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
