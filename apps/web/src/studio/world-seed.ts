export const SEED_PARAMETER = 'seed';
export const SEED_RANGE = 1_000_000;

/**
 * Reads the chaos seed a shared studio link carries, so the phone replays the same run.
 * @param search The page's query string.
 * @returns The seed, or null when the link has none or it is malformed.
 */
export function seedFromSearch(search: string): number | null {
	const text = new URLSearchParams(search).get(SEED_PARAMETER);

	if (!text || !/^\d{1,7}$/.test(text)) {
		return null;
	}

	const seed = Number(text);

	return seed < SEED_RANGE ? seed : null;
}

/**
 * Puts the chaos seed into a URL, or takes it out, keeping every other part.
 * @param href The current URL.
 * @param seed The seed, or null to remove it.
 * @returns The URL to show.
 */
export function withSeed(href: string, seed: number | null): string {
	const url = new URL(href);

	if (seed === null) {
		url.searchParams.delete(SEED_PARAMETER);
	} else {
		url.searchParams.set(SEED_PARAMETER, String(seed));
	}

	return url.toString();
}
