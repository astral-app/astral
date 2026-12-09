import { createFileRoute } from "@tanstack/solid-router";
import { readSearch } from "~/addons/catalog";
import { AddonListing } from "~/addons/listing";

export const Route = createFileRoute("/addons/_listing/packs")({
	validateSearch: readSearch,
	head: () => ({ meta: [{ title: "Packs · astral" }] }),
	component: () => {
		// Hooks run here, in the component body: a JSX prop is a lazy getter that may run outside it.
		const search = Route.useSearch();
		const navigate = Route.useNavigate();
		return <AddonListing tab="packs" search={search} onSearch={(next) => navigate({ search: next, replace: true })} />;
	},
});
