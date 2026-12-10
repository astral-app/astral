import '~/docs/docs.css';
import '~/docs/mdx/mdx.css';
import '~/docs/search.css';

import { createFileRoute, notFound } from '@tanstack/solid-router';
import { Show } from 'solid-js';

import { findPage, pageBody } from '~/docs/registry';
import { DocsShell, DocsTop } from '~/docs/shell';

export const Route = createFileRoute('/docs/$section/$slug')({
	loader: async ({ params }) => {
		const page = findPage(params.section, params.slug);

		if (!page) {
			throw notFound();
		}

		// Fetch the page's chunk with the route, so it renders without a loading state.
		await pageBody(page).preload();

		// Only plain data crosses the SSR boundary; the page itself is looked up again on render.
		return { title: page.title, description: page.description };
	},
	head: ({ loaderData }) => ({
		meta: [
			{ title: loaderData ? `${loaderData.title} · astral docs` : 'astral docs' },
			...(loaderData?.description
				? [{ name: 'description', content: loaderData.description }]
				: []),
		],
	}),
	component: DocPage,
});

function DocPage() {
	const params = Route.useParams();
	const page = () => findPage(params().section, params().slug);

	// Mounted once across pages: the section pill slides and the sidebar keeps its scroll.
	return (
		<Show when={page()}>
			{(current) => (
				<div class='docs wrap'>
					<DocsTop page={current()} />
					<DocsShell page={current()} />
				</div>
			)}
		</Show>
	);
}
