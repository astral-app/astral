const PAGE_FILE = /(?:^|\/)index\.html$/;
const MOVED_PAGES = new Set(['playground', 'studio/phone']);

/**
 * Lists the site's pages for search engines.
 * @param origin The site's address.
 * @param files The built pages' files, such as `docs/user/overview/index.html`.
 * @returns The sitemap.
 */
export function sitemap(origin: string, files: string[]): string {
	const addresses = files
		.map((file) => file.replace(PAGE_FILE, ''))
		.filter((path) => !MOVED_PAGES.has(path))
		.sort()
		.map((path) => `\t<url><loc>${origin}/${path}</loc></url>`);

	return [
		'<?xml version="1.0" encoding="UTF-8"?>',
		'<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">',
		...addresses,
		'</urlset>\n',
	].join('\n');
}

/**
 * Lets search engines in and shows them the sitemap.
 * @param origin The site's address.
 * @returns The `robots.txt`.
 */
export function robots(origin: string): string {
	return `User-agent: *\nAllow: /\n\nSitemap: ${origin}/sitemap.xml\n`;
}
