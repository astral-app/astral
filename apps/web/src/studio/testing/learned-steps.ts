import type { Attempt } from './hunt';

const STORAGE_KEY = 'astral.studio.learned-steps';
const MOST_ADDONS = 10;
const MOST_CRASHES = 20;

/** What hunts found out about one addon. */
export type Learned = {
	/** Steps that reached code nothing before them reached. */
	useful: Attempt[];
	/** Steps that made the addon fail once, newest first. They are kept after a fix, in case the bug returns. */
	failed: Attempt[];
};

type Stored = [plugin: string, learned: Learned][];

function readStored(): Stored {
	try {
		return JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '[]') as Stored;
	} catch {
		return [];
	}
}

/**
 * Finds what earlier hunts learned about an addon.
 * @param plugin The addon's id.
 * @returns The steps they kept.
 */
export function learnedAbout(plugin: string): Learned {
	return readStored().find(([id]) => id === plugin)?.[1] ?? { useful: [], failed: [] };
}

/**
 * Adds steps that failed to those that failed before, each once and the newest first.
 * @param failed The steps of this hunt.
 * @param before The steps of earlier hunts.
 * @returns Both, without the oldest when there are too many.
 */
export function withFailed(failed: Attempt[], before: Attempt[]): Attempt[] {
	const known = new Set<string>();

	return [...failed, ...before]
		.filter((attempt) => {
			const text = JSON.stringify(attempt);

			return !known.has(text) && known.add(text);
		})
		.slice(0, MOST_CRASHES);
}

/**
 * Keeps what a hunt learned about an addon, in place of what was kept before.
 * @param plugin The addon's id.
 * @param learned The steps to keep.
 */
export function keepLearned(plugin: string, learned: Learned) {
	const others = readStored().filter(([id]) => id !== plugin);

	try {
		localStorage.setItem(
			STORAGE_KEY,
			JSON.stringify([[plugin, learned], ...others].slice(0, MOST_ADDONS)),
		);
	} catch {
		return;
	}
}
