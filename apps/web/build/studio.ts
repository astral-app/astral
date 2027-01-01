import { spawn } from 'node:child_process';
import { join, resolve } from 'node:path';
import type { Plugin, ViteDevServer } from 'vite';

import { astralCommand } from './astral-command.ts';
import { compressAhead } from './precompress.ts';
import { studioOutput } from './studio-output.ts';

const REPOSITORY = resolve(import.meta.dirname, '../../..');
const QUICK_ENGINE = ['studio', 'build', '--preview', '--quick'];
const SETTLED_MS = 200;

/** Builds the engine again after a change to its Rust code, one build at a time, and shows it in the open pages. */
function rebuildsEngine(server: ViteDevServer) {
	const crates = join(REPOSITORY, 'crates');
	let timer: NodeJS.Timeout | undefined;
	let building = false;
	let changed = false;

	const build = () => {
		if (building) {
			changed = true;

			return;
		}

		const [command, ...first] = astralCommand();
		const begun = performance.now();

		building = true;
		changed = false;

		spawn(command, [...first, ...QUICK_ENGINE], { cwd: REPOSITORY, stdio: 'inherit' }).on(
			'close',
			(code) => {
				building = false;

				if (changed) {
					build();
				} else if (code === 0) {
					const seconds = ((performance.now() - begun) / 1000).toFixed(1);

					server.config.logger.info(`The studio's engine is new after ${seconds} s`);
					server.ws.send({ type: 'full-reload' });
				}
			},
		);
	};

	server.watcher.add(crates);
	server.watcher.on('change', (path) => {
		if (path.startsWith(crates) && path.endsWith('.rs') && path.includes('/src/')) {
			clearTimeout(timer);
			timer = setTimeout(build, SETTLED_MS);
		}
	});
}

/**
 * Builds the studio's engine, project rules, signed app check, shader check, painter and Discord icon pack with the astral CLI, for the studio's `?url` imports. The development server builds a quick engine, and a new one after every change to the Rust code.
 * @returns The plugin.
 */
export function astralStudio(): Plugin {
	return {
		name: 'astral-studio',
		config(_config, { command }) {
			if (command === 'build') {
				compressAhead(studioOutput('preview.wasm', 'studio', 'build', '--preview'));
			} else {
				studioOutput('preview.wasm', ...QUICK_ENGINE);
			}

			studioOutput('projects.wasm', 'site-wasm', 'projects');
			studioOutput('app-check.wasm', 'site-wasm', 'app-check');
			studioOutput('shader-check.wasm', 'site-wasm', 'shader-check');
			studioOutput('painter_bg.wasm', 'studio', 'build', '--painter');
			studioOutput('discord-icons.pack', 'studio', 'icons');
		},
		configureServer: rebuildsEngine,
	};
}
