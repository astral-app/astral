import { tanstackStart } from '@tanstack/solid-start/plugin/vite';
import solid from '@solidjs/vite-plugin';
import { defineConfig } from 'vite';

import { astralAddons, repoRoot } from './build/addons.ts';
import { astralLinkPreviews } from './build/og.ts';
import { astralStudio } from './build/studio.ts';
import { astralDocs } from './build/docs/index.ts';
import { astralRelease } from './build/release.ts';
import { astralToml } from './build/toml.ts';
import { addressSafe } from './build/cloudflare.ts';
import { astralIsolation } from './build/isolation.ts';
import { astralPrecompress } from './build/precompress.ts';
import { astralStudioOffline } from './build/studio-offline.ts';

export default defineConfig({
	plugins: [
		// First, so its MDX → JSX step runs before Solid compiles the JSX.
		astralDocs(),
		astralAddons(),
		astralRelease(),
		astralStudio(),
		astralLinkPreviews(),
		astralToml(),
		astralIsolation(),
		astralStudioOffline(),
		astralPrecompress(),
		// Prerender every page to static HTML; the site ships as plain files.
		tanstackStart({ prerender: { enabled: true, crawlLinks: true } }),
		solid({ ssr: true, extensions: ['.mdx'] }),
	],
	resolve: { tsconfigPaths: true },
	// ui-sdk's components and the core entries they import must share one copy of the core.
	optimizeDeps: { exclude: ['@ui-sdk/core'] },
	build: {
		target: 'es2022',
		rolldownOptions: { output: { sanitizeFileName: addressSafe } },
		// Addon art stays as files, so the catalog chunk holds data only and the browser fetches pictures on demand.
		assetsInlineLimit: (file) =>
			file.includes('/packages/addons/') || file.includes('/packages/assets/')
				? false
				: undefined,
	},
	// Addon icons and screenshots live elsewhere in the repository.
	server: { fs: { allow: [repoRoot] } },
	preview: { host: '127.0.0.1' },
});
