import { createFileRoute } from '@tanstack/solid-router';

import { AddonListing } from '~/addons/listing';
import { readSearch } from '~/addons/listing-search';

export const Route = createFileRoute('/addons/_listing/shaders')({
	validateSearch: readSearch,
	head: () => ({
		meta: [
			{ title: 'Shaders ~ astral' },
			{
				name: 'description',
				content:
					'Moving chat backgrounds for astral, the Discord client mod for iOS and Android.',
			},
		],
	}),
	component: () => {
		// Hooks run here, in the component body: a JSX prop is a lazy getter that may run outside it.
		const search = Route.useSearch();
		const navigate = Route.useNavigate();

		return (
			<AddonListing
				tab='shaders'
				search={search}
				onSearch={(next) => navigate({ search: next, replace: true })}
			/>
		);
	},
});
