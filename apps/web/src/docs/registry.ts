import { loaders, pages, sections, type PageBody } from 'virtual:astral-docs';
// The docs pages, read from `docs/` at build time (see `build/docs`).
import { lazy } from 'solid-js';

export type DocPage = (typeof pages)[number];
export type DocSection = DocPage['section'];
export { pages, sections };

type PageRef = Pick<DocPage, 'section' | 'slug'>;
type Body = ReturnType<typeof lazy<PageBody>>;
type Group = { group: string; icon: string | undefined; pages: DocPage[] };

/**
 * A page's `section/slug`.
 * @param page The page.
 * @returns Its key.
 */
export const pageKey = (page: PageRef) => `${page.section}/${page.slug}`;

/**
 * The page at a route's params.
 * @param section The section's key.
 * @param slug The page's slug.
 * @returns The page, if there is one.
 */
export const findPage = (section: string, slug: string) =>
	pages.find((page) => page.section === section && page.slug === slug);

/**
 * The page's URL.
 * @param page The page.
 * @returns Its path.
 */
export const pagePath = (page: DocPage) => `/docs/${page.section}/${page.slug}`;

const bodies = new Map<string, Body>();

/**
 * The page's compiled MDX, split into its own chunk and loaded on first use.
 * @param page The page.
 * @returns Its body component.
 */
export function pageBody(page: DocPage): Body {
	const key = pageKey(page);
	let body = bodies.get(key);

	if (!body) {
		body = lazy(loaders[key]);
		bodies.set(key, body);
	}

	return body;
}

/**
 * A section's pages, grouped as the sidebar shows them.
 * @param section The section's key.
 * @param list The pages to group.
 * @returns The groups in order.
 */
export function groupsOf(section: string, list: DocPage[] = pages): Group[] {
	const own = list.filter((page) => page.section === section);

	return [...new Set(own.map((page) => page.group))].map((group) => ({
		group,
		icon: own.find((page) => page.group === group)?.groupIcon,
		pages: own.filter((page) => page.group === group),
	}));
}
