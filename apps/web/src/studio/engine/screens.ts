const files = import.meta.glob<string>('../../../public/screens/*.bin', {
	query: '?url',
	import: 'default',
	eager: true,
});

/** The captured screens by name, as content-hashed URLs. */
export const SCREEN_URLS: Record<string, string> = Object.fromEntries(
	Object.entries(files).map(([path, url]) => [
		path.slice(path.lastIndexOf('/') + 1, -'.bin'.length),
		url,
	]),
);

/**
 * Finds the file of a captured screen.
 * @param name The screen's name, such as `flow`.
 * @returns Its URL.
 */
export function screenUrl(name: string): string {
	const url = SCREEN_URLS[name];

	if (!url) {
		throw new Error(`There is no captured screen named ${name}`);
	}

	return url;
}
