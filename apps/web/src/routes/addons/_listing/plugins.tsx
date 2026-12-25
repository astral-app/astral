import { createFileRoute } from '@tanstack/solid-router';

import { AddonListing } from '~/addons/listing';
import { readSearch } from '~/addons/listing-search';

export const Route = createFileRoute('/addons/_listing/plugins')({
	validateSearch: readSearch,
	head: () => ({
		meta: [
			{ title: 'Plugins ~ astral' },
			{
				name: 'description',
				content: 'Lua plugins for astral: add features to Discord on iOS and Android.',
			},
		],
	}),
	component: () => {
		// Hooks run here, in the component body: a JSX prop is a lazy getter that may run outside it.
		const search = Route.useSearch();
		const navigate = Route.useNavigate();

		return (
			<AddonListing
				tab='plugins'
				search={search}
				onSearch={(next) => navigate({ search: next, replace: true })}
			/>
		);
	},
});
