import { createFileRoute } from '@tanstack/solid-router';

import { AddonListing } from '~/addons/listing';
import { readSearch } from '~/addons/catalog';

export const Route = createFileRoute('/addons/_listing/plugins')({
	validateSearch: readSearch,
	head: () => ({ meta: [{ title: 'Plugins ~ astral' }] }),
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
