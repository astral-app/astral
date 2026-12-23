import type { Plugin } from 'vite';

import { site } from './addons.ts';

const RELEASE = 'virtual:astral-release';
const SIDELOAD_TOOLS = 'virtual:astral-sideload-tools';
const RESOLVED = '\0';

/**
 * Snapshots the newest release and the sideloading tools' current versions into the build with `astral site`, so the static page links real files and names real versions before any script runs; `null` offline.
 * @returns The plugin.
 */
export function astralRelease(): Plugin {
	return {
		name: 'astral-release',
		resolveId: (id) =>
			id === RELEASE || id === SIDELOAD_TOOLS ? `${RESOLVED}${id}` : undefined,
		load(id) {
			if (id === `${RESOLVED}${RELEASE}`) {
				return `export const release = ${site('release')};\n`;
			}

			return id === `${RESOLVED}${SIDELOAD_TOOLS}`
				? `export const sideloadTools = ${site('sideload-tools')};\n`
				: undefined;
		},
	};
}
