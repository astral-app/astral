import { existsSync, readFileSync } from 'node:fs';
import type { Plugin } from 'vite';

import { repoRoot } from './addons.ts';
import { studioOutput } from './studio-output.ts';

type Served = { url: string; path: string; type: string; hint: string };

const SERVED: Served[] = [
	{
		url: '/studio/preview.wasm',
		path: `${repoRoot}/target/studio/preview.wasm`,
		type: 'application/wasm',
		hint: 'run cargo astral studio build --preview',
	},
	{
		url: '/studio/discord-icons.pack',
		path: `${repoRoot}/target/studio/discord-icons.pack`,
		type: 'application/octet-stream',
		hint: 'run cargo astral studio icons',
	},
];

/**
 * Serves the studio's preview engine and Discord icon pack, built by the astral CLI, and copies them into the build.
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
		configureServer(server) {
			server.middlewares.use((request, response, next) => {
				const served = SERVED.find(({ url }) => url === request.url?.split('?')[0]);

				if (!served) {
					next();

					return;
				}

				if (!existsSync(served.path)) {
					response.statusCode = 404;
					response.end(served.hint);

					return;
				}

				response.setHeader('Content-Type', served.type);
				response.end(readFileSync(served.path));
			});
		},
		generateBundle() {
			if (this.environment.name !== 'client') {
				return;
			}

			for (const served of SERVED) {
				if (!existsSync(served.path)) {
					this.warn(`Failed to copy the studio file ${served.url}: ${served.hint}`);

					continue;
				}

				this.emitFile({
					type: 'asset',
					fileName: served.url.slice(1),
					source: readFileSync(served.path),
				});
			}
		},
	};
}
