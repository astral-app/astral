import type { Author } from '~/addons/types';

import { pluginFiles, type PluginFiles } from './plugin-files';

export type Remix = { name: string; authors: Author[]; source: string; modules?: PluginFiles };

/**
 * Reads the marketplace plugin named by `?remix=<id>`, then drops the parameter so a reload doesn't copy it again.
 * @returns The plugin to copy, or nothing.
 */
export async function readRemix(): Promise<Remix | undefined> {
	const url = new URL(location.href);
	const id = url.searchParams.get('remix');

	if (!id) {
		return undefined;
	}

	url.searchParams.delete('remix');
	history.replaceState(history.state, '', url);

	const { remixes } = await import('virtual:astral-addons/remix');

	const loaded = await remixes[id]?.();

	return loaded && { ...loaded.remix, modules: pluginFiles(loaded.remix.modules) };
}
