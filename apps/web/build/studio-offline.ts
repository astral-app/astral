import { createHash } from 'node:crypto';
import { readFileSync, readdirSync } from 'node:fs';
import { join, relative } from 'node:path';
import { type Plugin, transformWithOxc } from 'vite';

import { repoRoot, site } from './addons.ts';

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
const HASHED_COPIES = /^\/screens\/.*\.bin$/;
const DEVELOPMENT_BUILD = 'development';
const BUILD_ID_LENGTH = 16;

function publicFiles(): string[] {
	return readdirSync(PUBLIC_DIR, { recursive: true, withFileTypes: true })
		.filter((entry) => entry.isFile() && !entry.name.startsWith('.'))
		.map((entry) => `/${relative(PUBLIC_DIR, join(entry.parentPath, entry.name))}`)
		.filter((url) => !HASHED_COPIES.test(url));
}

function buildId(fileList: string): string {
	return createHash('sha256').update(fileList).digest('hex').slice(0, BUILD_ID_LENGTH);
}

async function workerScript(build: string): Promise<string> {
	const { code } = await transformWithOxc(readFileSync(WORKER_SOURCE, 'utf8'), WORKER_SOURCE, {
		define: { 'import.meta.env.STUDIO_BUILD': JSON.stringify(build) },
	});

	return code;
}

function served(
	build: string,
): Map<string, { type: string; body: () => Promise<string> | string }> {
	return new Map([
		[WORKER_URL, { type: 'text/javascript', body: () => workerScript(build) }],
		[MANIFEST_URL, { type: 'application/manifest+json', body: () => site('studio-manifest') }],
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
			const files = served(DEVELOPMENT_BUILD);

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

			const kept = Object.keys(bundle)
				.filter((name) => !SKIPPED_EXTENSIONS.some((extension) => name.endsWith(extension)))
				.map((name) => `/${name}`);

			const fileList = JSON.stringify([
				...new Set([MANIFEST_URL, ICON_URL, ...kept, ...publicFiles()]),
			]);

			for (const [url, file] of served(buildId(fileList))) {
				this.emitFile({ type: 'asset', fileName: url.slice(1), source: await file.body() });
			}

			this.emitFile({
				type: 'asset',
				fileName: FILE_LIST_URL.slice(1),
				source: fileList,
			});
		},
	};
}
