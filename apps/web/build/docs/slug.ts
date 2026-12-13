/**
 * Turns heading text into an id: `astral.ui.toast` becomes `astral-ui-toast`.
 * @param text The heading's text.
 * @returns The id.
 */
export function slugify(text: string): string {
	const slug = text
		.toLowerCase()
		.replace(/[^a-z0-9]+/g, '-')
		.replace(/^-+|-+$/g, '');

	return slug || 'section';
}
