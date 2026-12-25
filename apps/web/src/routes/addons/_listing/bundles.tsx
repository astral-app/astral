import { createFileRoute } from '@tanstack/solid-router';

import { AddonListing } from '~/addons/listing';
import { readSearch } from '~/addons/listing-search';

export const Route = createFileRoute('/addons/_listing/bundles')({
	validateSearch: readSearch,
	head: () => ({
		meta: [
			{ title: 'Bundles ~ astral' },
			{
				name: 'description',
				content:
					'Themes and packs that belong together, applied in one tap, for astral, the Discord client mod for iOS and Android.',
			},
		],
	}),
	component: () => {
		// Hooks run here, in the component body: a JSX prop is a lazy getter that may run outside it.
		const search = Route.useSearch();
		const navigate = Route.useNavigate();

		return (
			<AddonListing
				tab='bundles'
				search={search}
				onSearch={(next) => navigate({ search: next, replace: true })}
			/>
		);
	},
});
