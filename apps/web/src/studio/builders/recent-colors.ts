import { cell } from '~/studio/cell';

const STORAGE_KEY = 'astral.studio.recent-colors';
const LIMIT = 10;

function readStored(): string[] {
	try {
		const stored: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '[]');

		return Array.isArray(stored)
			? stored.filter((color): color is string => typeof color === 'string').slice(0, LIMIT)
			: [];
	} catch {
		return [];
	}
}

const recent = cell<string[]>(readStored());

/**
 * The colours picked last, newest first, shared by every colour field.
 * @returns Up to ten `#RRGGBB` colours.
 */
export function recentColors(): string[] {
	return recent.get();
}

/**
 * Puts a colour at the front of the recent colours and saves them.
 * @param color The colour picked, as `#RRGGBB`.
 */
export function rememberColor(color: string): void {
	const picked = color.toUpperCase();
	const next = [picked, ...recent.get().filter((known) => known !== picked)].slice(0, LIMIT);

	recent.set(next);

	try {
		localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
	} catch {
		return;
	}
}
