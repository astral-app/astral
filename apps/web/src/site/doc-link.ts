/**
 * Typed `Link` props for a docs page: `<Link {...docLink("user", "overview")}>`.
 * @param section The page's section.
 * @param slug The page's slug.
 * @returns The props.
 */
export const docLink = (section: 'user' | 'developer' | 'sdk', slug: string) => ({
	to: '/docs/$section/$slug' as const,
	params: { section, slug },
});
