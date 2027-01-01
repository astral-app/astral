export const MAIN_FILE = 'main.lua';
export const PLUGIN_FILES = '**/*.{lua,toml,png,webp,mp3,m4a,aac,wav,caf}';

const TEXT_FILE = /\.(?:lua|toml)$/;

const DEEPEST_FILE = 4;

/**
 * A plugin as the studio takes it: its folder's name, its main.lua, its other files by path, and its pictures and
 * sounds in base64.
 */
export type Plugin = {
	title: string;
	source: string;
	modules: Record<string, string>;
	media: Record<string, string>;
};

/**
 * Tells a plugin's code from its pictures and sounds.
 * @param path The file's path.
 * @returns True for Lua and TOML files.
 */
export function isText(path: string): boolean {
	return TEXT_FILE.test(path);
}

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
 * @param files The text of each file, or its bytes in base64 when it is a picture or sound, by its path in the folder.
 * @returns The plugin.
 */
export function pluginIn(folder: string, files: Map<string, string>): Plugin {
	const entries = [...files];
	const { [MAIN_FILE]: source = '', ...modules } = Object.fromEntries(
		entries.filter(([path]) => isText(path)),
	);
	const media = Object.fromEntries(entries.filter(([path]) => !isText(path)));

	return { title: folder.split('/').pop() || 'Plugin', source, modules, media };
}
