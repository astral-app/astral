export const MAIN_FILE = 'main.lua';
export const PLUGIN_FILES = '**/*.{lua,toml}';

const DEEPEST_FILE = 4;

/** A plugin as the studio takes it: its folder's name, its main.lua and its other files by path. */
export type Plugin = { title: string; source: string; modules: Record<string, string> };

/**
 * The folders that could be the plugin a file belongs to, the nearest first.
 * @param path The file's path, with / between folders.
 * @returns The folders above it that a plugin's file can be in.
 */
export function possibleFolders(path: string): string[] {
	const parts = path.split('/').slice(0, -1);

	return Array.from({ length: Math.min(DEEPEST_FILE, parts.length) }, (_, up) =>
		parts.slice(0, parts.length - up).join('/'),
	).filter(Boolean);
}

/**
 * Puts a plugin together from the files in its folder.
 * @param folder The folder's path.
 * @param files The text of each file, by its path in the folder.
 * @returns The plugin.
 */
export function pluginIn(folder: string, files: Map<string, string>): Plugin {
	const { [MAIN_FILE]: source = '', ...modules } = Object.fromEntries(files);

	return { title: folder.split('/').pop() || 'Plugin', source, modules };
}
