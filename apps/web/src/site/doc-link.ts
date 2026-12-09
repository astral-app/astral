/** Typed `Link` props for a docs page: `<Link {...docLink("user", "overview")}>`. */
export const docLink = (section: "user" | "developer", slug: string) => ({
	to: "/docs/$section/$slug" as const,
	params: { section, slug },
});
