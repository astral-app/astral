import { createSignal } from 'solid-js';

import type { Version } from '~/studio/workspace/history';

const [scrubbedTheme, setScrubbedTheme] = createSignal<string | null>(null);

export {
	/** The past version of the theme the phone wears while scrubbing, or null for the one being edited. */
	scrubbedTheme,
	/** Puts a past version of the theme on the phone; null goes back to the one being edited. */
	setScrubbedTheme,
};

/**
 * The version a position on the scrubber shows, the oldest at 0 and the one being edited last.
 * @param versions The saved versions, newest first.
 * @param position The scrubber's position, from 0 to the number of versions.
 * @returns The version, or undefined for the one being edited.
 */
export function versionAt(versions: Version[], position: number): Version | undefined {
	return position >= versions.length ? undefined : versions[versions.length - 1 - position];
}
