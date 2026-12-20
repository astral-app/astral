import { readFileSync, readdirSync } from 'node:fs';
import { join, relative } from 'node:path';
import { type Plugin, transformWithOxc } from 'vite';

import { repoRoot } from './addons.ts';

const WORKER_URL = '/studio-service-worker.js';
const WORKER_SOURCE = join(
	import.meta.dirname,
	'..',
	'src',
	'studio',
	'offline',
	'service-worker.ts',
);
const MANIFEST_URL = '/studio.webmanifest';
const ICON_URL = '/studio-icon.svg';
const ICON_SOURCE = join(repoRoot, 'packages', 'assets', 'logo.svg');
const PUBLIC_DIR = join(import.meta.dirname, '..', 'public');
const FILE_LIST_URL = '/studio-offline.json';
const SKIPPED_EXTENSIONS = ['.map', '.html'];
const ALWAYS_KEPT = [
	'/studio/preview.wasm',
	'/studio/discord-icons.pack',
	'/screens/flow.bin',
	MANIFEST_URL,
	ICON_URL,
];

const MANIFEST = {
	name: 'astral addon studio',
	short_name: 'astral studio',
	description: 'Build astral addons against a simulated Discord, offline.',
	start_url: '/studio',
	scope: '/studio',
	display: 'standalone',
	background_color: '#101014',
	theme_color: '#101014',
	icons: [{ src: ICON_URL, sizes: 'any', type: 'image/svg+xml', purpose: 'any' }],
};

function publicFiles(): string[] {
	return readdirSync(PUBLIC_DIR, { recursive: true, withFileTypes: true })
		.filter((entry) => entry.isFile() && !entry.name.startsWith('.'))
		.map((entry) => `/${relative(PUBLIC_DIR, join(entry.parentPath, entry.name))}`);
}

async function workerScript(): Promise<string> {
	const { code } = await transformWithOxc(readFileSync(WORKER_SOURCE, 'utf8'), WORKER_SOURCE);

	return code;
}

function served(): Map<string, { type: string; body: () => Promise<string> | string }> {
	return new Map([
		[WORKER_URL, { type: 'text/javascript', body: workerScript }],
		[MANIFEST_URL, { type: 'application/manifest+json', body: () => JSON.stringify(MANIFEST) }],
		[ICON_URL, { type: 'image/svg+xml', body: () => readFileSync(ICON_SOURCE, 'utf8') }],
	]);
}

/**
 * Builds the studio's service worker, web app manifest and the list of files it keeps for offline use.
 * @returns The plugin.
 */
export function astralStudioOffline(): Plugin {
	return {
		name: 'astral-studio-offline',
		configureServer(server) {
			const files = served();

			server.middlewares.use(async (request, response, next) => {
				const file = files.get(request.url?.split('?')[0] ?? '');

				if (!file) {
					next();

					return;
				}

				response.setHeader('Content-Type', file.type);
				response.end(await file.body());
			});
		},
		async generateBundle(_options, bundle) {
			if (this.environment.name !== 'client') {
				return;
			}

			for (const [url, file] of served()) {
				this.emitFile({ type: 'asset', fileName: url.slice(1), source: await file.body() });
			}

			const kept = Object.keys(bundle)
				.filter((name) => !SKIPPED_EXTENSIONS.some((extension) => name.endsWith(extension)))
				.map((name) => `/${name}`);

			this.emitFile({
				type: 'asset',
				fileName: FILE_LIST_URL.slice(1),
				source: JSON.stringify([...new Set([...ALWAYS_KEPT, ...kept, ...publicFiles()])]),
			});
		},
	};
}
