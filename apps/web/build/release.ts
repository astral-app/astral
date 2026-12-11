// Serves `virtual:astral-release`: the newest release on GitHub when the site was built, or `null` offline.
import type { Plugin } from 'vite';

import { fetchLatestRelease } from '../src/install/release.ts';

const virtualId = 'virtual:astral-release';
const resolvedId = `\0${virtualId}`;

/**
 * Snapshots the newest release into the build, so the static page links real files before any script runs.
 * @returns The plugin.
 */
export function astralRelease(): Plugin {
	return {
		name: 'astral-release',
		resolveId: (id) => (id === virtualId ? resolvedId : undefined),
		async load(id) {
			if (id !== resolvedId) {
				return undefined;
			}

			const release = await fetchLatestRelease(process.env.GITHUB_TOKEN);

			return `export const release = ${JSON.stringify(release)};\n`;
		},
	};
}
