import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import type { Plugin } from 'vite';

import { repoRoot } from './addons.ts';

const CARDS = join(repoRoot, 'target/og');
const ROUTE = '/og/';

function drawCards() {
	execFileSync('cargo', ['astral', 'og', '--output', 'target/og'], {
		cwd: repoRoot,
		stdio: 'inherit',
	});
}

/**
 * Draws the link preview cards with the Rust renderer, serves them in dev and copies them into the build.
 * @returns The plugin.
 */
export function astralLinkPreviews(): Plugin {
	let building = false;

	return {
		name: 'astral-link-previews',
		configResolved(config) {
			building = config.command === 'build';
		},
		configureServer(server) {
			server.middlewares.use((request, response, next) => {
				const path = request.url?.split('?')[0] ?? '';
				const file = join(CARDS, path.slice(ROUTE.length));

				if (!path.startsWith(ROUTE) || path.includes('..') || !existsSync(file)) {
					next();

					return;
				}

				response.setHeader('Content-Type', 'image/png');
				response.end(readFileSync(file));
			});
		},
		buildStart() {
			if (this.environment.name === 'client' && (building || !existsSync(CARDS))) {
				drawCards();
			}
		},
		generateBundle() {
			if (this.environment.name !== 'client') {
				return;
			}

			for (const name of readdirSync(CARDS).filter((file) => file.endsWith('.png'))) {
				this.emitFile({
					type: 'asset',
					fileName: `${ROUTE.slice(1)}${name}`,
					source: readFileSync(join(CARDS, name)),
				});
			}
		},
	};
}
