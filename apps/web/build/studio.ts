import type { Plugin } from 'vite';

import { studioOutput } from './studio-output.ts';

/**
 * Builds the studio's engines, painter and Discord icon pack with the astral CLI, for the studio's `?url` imports.
 * @returns The plugin.
 */
export function astralStudio(): Plugin {
	return {
		name: 'astral-studio',
		config() {
			studioOutput('pluto.wasm', 'studio', 'build');
			studioOutput('preview.wasm', 'studio', 'build', '--preview');
			studioOutput('painter_bg.wasm', 'studio', 'build', '--painter');
			studioOutput('discord-icons.pack', 'studio', 'icons');
		},
	};
}
