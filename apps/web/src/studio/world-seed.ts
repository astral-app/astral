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

export const CROWD_PARAMETER = 'members';
export const PACES = ['calm', 'normal', 'busy'] as const;

/** How the simulated members behave: the seed that decides who does what, how lively they are, and whether a model writes. */
export type CrowdChoice = { seed: number; pace: (typeof PACES)[number]; model: boolean };

/**
 * Reads the simulated members a shared studio link carries.
 * @param search The page's query string.
 * @returns The members, writing the prepared lines, or null when the link has none or it is malformed.
 */
export function crowdFromSearch(search: string): CrowdChoice | null {
	const [seed, name] = (new URLSearchParams(search).get(CROWD_PARAMETER) ?? '').split('-');
	const pace = PACES.find((known) => known === name);

	return pace && /^\d{1,6}$/.test(seed) ? { seed: Number(seed), pace, model: false } : null;
}

/**
 * Puts the simulated members into a URL, or takes them out, keeping every other part.
 * @param href The current URL.
 * @param crowd The members, or null to remove them.
 * @returns The URL to show.
 */
export function withCrowd(href: string, crowd: CrowdChoice | null): string {
	const url = new URL(href);

	if (crowd) {
		url.searchParams.set(CROWD_PARAMETER, `${crowd.seed}-${crowd.pace}`);
	} else {
		url.searchParams.delete(CROWD_PARAMETER);
	}

	return url.toString();
}
