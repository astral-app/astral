import type { Plugin } from 'vite';

import { studioOutput } from './studio-output.ts';

/**
 * Builds the studio's engine, project rules, painter and Discord icon pack with the astral CLI, for the studio's `?url` imports.
 * @returns The plugin.
 */
export function astralStudio(): Plugin {
	return {
		name: 'astral-studio',
		config() {
			studioOutput('preview.wasm', 'studio', 'build', '--preview');
			studioOutput('projects.wasm', 'site-wasm', 'projects');
			studioOutput('painter_bg.wasm', 'studio', 'build', '--painter');
			studioOutput('discord-icons.pack', 'studio', 'icons');
		},
	};
}
