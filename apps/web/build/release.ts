import type { Plugin } from 'vite';

import { site } from './addons.ts';

const virtualId = 'virtual:astral-release';
const resolvedId = `\0${virtualId}`;

/**
 * Snapshots the newest release into the build with `astral site release`, so the static page links real files before any script runs; `null` offline.
 * @returns The plugin.
 */
export function astralRelease(): Plugin {
	return {
		name: 'astral-release',
		resolveId: (id) => (id === virtualId ? resolvedId : undefined),
		load(id) {
			return id === resolvedId ? `export const release = ${site('release')};\n` : undefined;
		},
	};
}
