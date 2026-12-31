import type { Plugin } from 'vite';

import { compressAhead } from './precompress.ts';
import { studioOutput } from './studio-output.ts';

/**
 * Builds the studio's engine, project rules, signed app check, shader check, painter and Discord icon pack with the astral CLI, for the studio's `?url` imports.
 * @returns The plugin.
 */
export function astralStudio(): Plugin {
	return {
		name: 'astral-studio',
		config(_config, { command }) {
			const engine = studioOutput('preview.wasm', 'studio', 'build', '--preview');

			if (command === 'build') {
				compressAhead(engine);
			}

			studioOutput('projects.wasm', 'site-wasm', 'projects');
			studioOutput('app-check.wasm', 'site-wasm', 'app-check');
			studioOutput('shader-check.wasm', 'site-wasm', 'shader-check');
			studioOutput('painter_bg.wasm', 'studio', 'build', '--painter');
			studioOutput('discord-icons.pack', 'studio', 'icons');
		},
	};
}
