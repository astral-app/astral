type Slugger = (text: string) => string;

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

/**
 * A fresh slugger per page, so a repeated heading gets `-1`, `-2`.
 * @returns The slugger.
 */
export function createSlugger(): Slugger {
	const seen = new Map<string, number>();

	return (text) => {
		const base = slugify(text);
		const count = seen.get(base) ?? 0;

		seen.set(base, count + 1);

		return count ? `${base}-${count}` : base;
	};
}
