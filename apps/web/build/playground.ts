import { existsSync, readFileSync } from 'node:fs';
import type { Plugin } from 'vite';

import { repoRoot } from './addons.ts';
import { studioOutput } from './studio-output.ts';

const PREVIEW_URL = '/playground/preview.wasm';
const PREVIEW_PATH = `${repoRoot}/target/studio/preview.wasm`;
const PREVIEW_HINT = 'run cargo astral studio build --preview';

/**
 * Serves the playground's preview engine, built from the repository's Rust core, and copies it into the build.
 * @returns The plugin.
 */
export function astralPlayground(): Plugin {
	return {
		name: 'astral-playground',
		config() {
			studioOutput('pluto.wasm', 'studio', 'build');
			studioOutput('preview.wasm', 'studio', 'build', '--preview');
		},
		configureServer(server) {
			server.middlewares.use((request, response, next) => {
				if (request.url?.split('?')[0] !== PREVIEW_URL) {
					next();

					return;
				}

				if (!existsSync(PREVIEW_PATH)) {
					response.statusCode = 404;
					response.end(PREVIEW_HINT);

					return;
				}

				response.setHeader('Content-Type', 'application/wasm');
				response.end(readFileSync(PREVIEW_PATH));
			});
		},
		generateBundle() {
			if (this.environment.name !== 'client') {
				return;
			}

			if (!existsSync(PREVIEW_PATH)) {
				this.warn(`Failed to copy the playground engine ${PREVIEW_URL}: ${PREVIEW_HINT}`);

				return;
			}

			this.emitFile({
				type: 'asset',
				fileName: PREVIEW_URL.slice(1),
				source: readFileSync(PREVIEW_PATH),
			});
		},
	};
}
