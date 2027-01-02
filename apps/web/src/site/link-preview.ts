const SITE = 'https://astral.llc';

/**
 * Builds the Open Graph and Twitter tags that make a link unfurl with its card.
 * @param card The card's file under `/og/`, drawn by `whizzler astral og`, or its whole address.
 * @param title The page's title.
 * @param description The page's description.
 * @returns The meta tags.
 */
export function linkPreview(card: string, title: string, description: string) {
	const image = new URL(card, `${SITE}/og/`).href;

	return [
		{ property: 'og:type', content: 'website' },
		{ property: 'og:site_name', content: 'astral' },
		{ property: 'og:title', content: title },
		{ property: 'og:description', content: description },
		{ property: 'og:image', content: image },
		{ property: 'og:image:width', content: '1200' },
		{ property: 'og:image:height', content: '630' },
		{ name: 'twitter:card', content: 'summary_large_image' },
		{ name: 'twitter:image', content: image },
	];
}
