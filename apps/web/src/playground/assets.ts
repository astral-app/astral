// The files the playground fetches at runtime, bundled from the repository so the site serves them next to the page.
import permissionsUrl from '../../../../packages/sdk/permissions.toml?url';
import sdkUrl from '../../../../packages/sdk/library/astral.lua?url';
import mockUrl from '../../../../packages/playground/mock.lua?url';

const themes = import.meta.glob<string>('../../../../packages/addons/themes/*.toml', {
	query: '?url',
	import: 'default',
	eager: true,
});
const palettes = import.meta.glob<string>('../../../../docs/themes/palettes/*.toml', {
	query: '?url',
	import: 'default',
	eager: true,
});

function byName(urls: Record<string, string>, folder: string): Record<string, string> {
	const named: Record<string, string> = {};

	for (const [path, url] of Object.entries(urls)) {
		named[`${folder}/${path.slice(path.lastIndexOf('/') + 1)}`] = url;
	}

	return named;
}

const files: Record<string, string> = {
	'mock.lua': mockUrl,
	'astral.lua': sdkUrl,
	'permissions.toml': permissionsUrl,
	...byName(themes, 'themes'),
	...byName(palettes, 'palettes'),
};

/**
 * Where a playground file is served, such as `mock.lua` or `themes/ember.toml`.
 * @param path The path the Svelte playground fetched, relative to its page.
 * @returns The bundled URL, or the path itself when it is not a known file.
 */
export function assetUrl(path: string): string {
	return files[path] ?? path;
}
