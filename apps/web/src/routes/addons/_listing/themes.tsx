import { createFileRoute } from '@tanstack/solid-router';

import { AddonListing } from '~/addons/listing';
import { readSearch } from '~/addons/listing-search';

export const Route = createFileRoute('/addons/_listing/themes')({
	validateSearch: readSearch,
	head: () => ({
		meta: [
			{ title: 'Themes ~ astral' },
			{
				name: 'description',
				content: 'Themes for astral: recolour Discord on iOS and Android.',
			},
		],
	}),
	component: () => {
		// Hooks run here, in the component body: a JSX prop is a lazy getter that may run outside it.
		const search = Route.useSearch();
		const navigate = Route.useNavigate();

		return (
			<AddonListing
				tab='themes'
				search={search}
				onSearch={(next) => navigate({ search: next, replace: true })}
			/>
		);
	},
});
