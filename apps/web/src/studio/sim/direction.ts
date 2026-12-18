import { createSignal } from 'solid-js';

export type Direction = 'ltr' | 'rtl';

const RIGHT_TO_LEFT_LANGUAGES = new Set(['ar', 'fa', 'he', 'ur', 'ps', 'yi', 'ckb', 'dv']);
const [mirrored, setMirrored] = createSignal(false);
let scoped: Direction | undefined;

/**
 * The direction the simulated screen lays out in.
 * @returns The direction of the phone being laid out or painted, else `rtl` while the studio mirrors every screen.
 */
export function screenDirection(): Direction {
	return scoped ?? (mirrored() ? 'rtl' : 'ltr');
}

/**
 * The direction a phone in a language lays out in.
 * @param locale The phone's language, such as `ar` or `en-US`.
 * @returns `rtl` for a right-to-left language or while the studio mirrors every screen.
 */
export function directionFor(locale: string): Direction {
	const language = locale.split('-')[0]?.toLowerCase() ?? '';

	return RIGHT_TO_LEFT_LANGUAGES.has(language) || mirrored() ? 'rtl' : 'ltr';
}

/**
 * The direction an element of a phone screen lays out in.
 * @param element The element.
 * @returns The `dir` of its nearest ancestor that has one.
 */
export function directionOf(element: Element): Direction {
	return element.closest('[dir]')?.getAttribute('dir') === 'rtl' ? 'rtl' : 'ltr';
}

/**
 * Lays out or paints one phone in its own direction.
 * @template T What the work returns.
 * @param direction The phone's direction.
 * @param work The layout or painting.
 * @returns What the work returned.
 */
export function inDirection<T>(direction: Direction, work: () => T): T {
	const outer = scoped;

	scoped = direction;

	try {
		return work();
	} finally {
		scoped = outer;
	}
}

/**
 * Mirrors the simulated screen, as a right-to-left language would.
 * @param next Whether to lay out right to left.
 */
export function setRightToLeft(next: boolean) {
	setMirrored(next);
}
