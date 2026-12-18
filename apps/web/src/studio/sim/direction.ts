import { createSignal } from 'solid-js';

const [mirrored, setMirrored] = createSignal(false);

/**
 * The direction the simulated screen lays out in.
 * @returns `rtl` while the studio mirrors the screen, otherwise `ltr`.
 */
export function screenDirection(): 'ltr' | 'rtl' {
	return mirrored() ? 'rtl' : 'ltr';
}

/**
 * Mirrors the simulated screen, as a right-to-left language would.
 * @param next Whether to lay out right to left.
 */
export function setRightToLeft(next: boolean) {
	setMirrored(next);
}
