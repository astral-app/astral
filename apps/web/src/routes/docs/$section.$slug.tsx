import { createFileRoute, notFound } from "@tanstack/solid-router";
import { For } from "solid-js";
import { findPage } from "~/docs/registry";
import { DocsShell } from "~/docs/shell";
import "~/docs/docs.css";

export const Route = createFileRoute("/docs/$section/$slug")({
	loader: ({ params }) => {
		const page = findPage(params.section, params.slug);
		if (!page) throw notFound();
		// Only plain data crosses the SSR boundary; the page itself is looked up again on render.
		return { title: page.title };
	},
	head: ({ loaderData }) => ({ meta: [{ title: loaderData ? `${loaderData.title} · astral docs` : "astral docs" }] }),
	component: DocPage,
});

function DocPage() {
	const params = Route.useParams();
	const page = () => findPage(params().section, params().slug);
	// Keyed on the page, so the shell (and its TOC state) is rebuilt on navigation.
	return <For each={page() ? [page()!] : []}>{(current) => <DocsShell page={current} />}</For>;
}
