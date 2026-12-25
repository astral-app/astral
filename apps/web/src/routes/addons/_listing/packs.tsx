import { createFileRoute } from '@tanstack/solid-router';

import { AddonListing } from '~/addons/listing';
import { readSearch } from '~/addons/listing-search';

export const Route = createFileRoute('/addons/_listing/packs')({
	validateSearch: readSearch,
	head: () => ({
		meta: [
			{ title: 'Packs ~ astral' },
			{
				name: 'description',
				content:
					'Icon, emoji, font and sound packs for astral, the Discord client mod for iOS and Android.',
			},
		],
	}),
	component: () => {
		// Hooks run here, in the component body: a JSX prop is a lazy getter that may run outside it.
		const search = Route.useSearch();
		const navigate = Route.useNavigate();

		return (
			<AddonListing
				tab='packs'
				search={search}
				onSearch={(next) => navigate({ search: next, replace: true })}
			/>
		);
	},
});
