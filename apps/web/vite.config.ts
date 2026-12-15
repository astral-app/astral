import { tanstackStart } from '@tanstack/solid-start/plugin/vite';
import solid from '@solidjs/vite-plugin';
import { defineConfig } from 'vite';

import { astralAddons, repoRoot } from './build/addons.ts';
import { astralLinkPreviews } from './build/og.ts';
import { astralPlayground } from './build/playground.ts';
import { astralDocs } from './build/docs/index.ts';
import { astralRelease } from './build/release.ts';
import { astralToml } from './build/toml.ts';

export default defineConfig({
	plugins: [
		// First, so its MDX → JSX step runs before Solid compiles the JSX.
		astralDocs(),
		astralAddons(),
		astralRelease(),
		astralPlayground(),
		astralLinkPreviews(),
		astralToml(),
		// Prerender every page to static HTML; the site ships as plain files.
		tanstackStart({ prerender: { enabled: true, crawlLinks: true } }),
		solid({ ssr: true, extensions: ['.mdx'] }),
	],
	resolve: { tsconfigPaths: true },
	// ui-sdk's components and the core entries they import must share one copy of the core.
	optimizeDeps: { exclude: ['@ui-sdk/core'] },
	build: {
		target: 'es2022',
		// Addon art stays as files, so the catalog chunk holds data only and the browser fetches pictures on demand.
		assetsInlineLimit: (file) =>
			file.includes('/packages/addons/') || file.includes('/packages/assets/')
				? false
				: undefined,
	},
	// Addon icons and screenshots live elsewhere in the repository.
	server: { fs: { allow: [repoRoot] } },
});
