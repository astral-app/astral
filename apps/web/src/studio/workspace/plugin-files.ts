/** A plugin's files beside its main.lua, by path in its folder. */
export type PluginFiles = Record<string, string>;

export const MAIN_FILE = 'main.lua';

const TESTS = 'tests/';
const SETTINGS = 'settings.toml';
const DEEPEST = 4;
const PART = /^[\w-][\w.-]*$/;

function isLua(path: string): boolean {
	return path.endsWith('.lua');
}

/**
 * Says why a phone can't keep a file under a name.
 * @param path The path in the plugin's folder.
 * @returns The reason, or nothing when it can.
 */
export function nameProblem(path: string): string | undefined {
	const parts = path.split('/');

	return parts.length > DEEPEST || !parts.every((part) => PART.test(part) && !part.includes('..'))
		? 'Use letters, digits, - and _, with / between folders.'
		: undefined;
}

/**
 * Says why a plugin can't have a text file at a path.
 * @param path The path in the plugin's folder.
 * @returns The reason, or nothing when it can.
 */
export function pathProblem(path: string): string | undefined {
	const base = path.split('/').at(-1) ?? '';
	const stem = base.slice(0, base.lastIndexOf('.'));
	const problem = nameProblem(path);

	if (path === MAIN_FILE || path === 'manifest.toml') {
		return `Every plugin already has ${path}.`;
	}

	if (problem) {
		return problem;
	}

	if (isLua(path)) {
		return stem.includes('.') ? "A Lua file's name can't have another dot in it." : undefined;
	}

	return path === SETTINGS || /^i18n\/[\w-]+\.toml$/.test(path)
		? undefined
		: 'A file is a .lua file, i18n/<language>.toml or settings.toml.';
}

/**
 * Keeps the files a plugin can have, from anything read from outside.
 * @param value What was read.
 * @returns The files, or undefined when there are none.
 */
export function pluginFiles(value: unknown): PluginFiles | undefined {
	const files = Object.entries(typeof value === 'object' && value !== null ? value : {}).filter(
		(entry): entry is [string, string] =>
			typeof entry[1] === 'string' && pathProblem(entry[0]) === undefined,
	);

	return files.length > 0 ? Object.fromEntries(files) : undefined;
}

/**
 * A plugin's paths in the order its tabs show them.
 * @param paths Its files beside main.lua.
 * @returns `main.lua`, then the others by name.
 */
export function pathsOf(paths: string[]): string[] {
	return [MAIN_FILE, ...paths.toSorted()];
}

/**
 * The files that go to a phone: all but the tests.
 * @param files The plugin's files.
 * @returns Those files.
 */
export function shippedFiles(files: PluginFiles): PluginFiles {
	return Object.fromEntries(Object.entries(files).filter(([path]) => !path.startsWith(TESTS)));
}

/**
 * All the code a plugin runs, to find out what it needs.
 * @param source Its main.lua.
 * @param files Its other files.
 * @returns Every Lua file but the tests, one after another.
 */
export function pluginCode(source: string, files: PluginFiles): string {
	const modules = Object.entries(shippedFiles(files)).filter(([path]) => isLua(path));

	return [source, ...modules.map(([, text]) => text)].join('\n');
}

/**
 * The name Lua and the phone know a file's code by.
 * @param plugin The plugin's id.
 * @param path The file's path.
 * @returns The chunk's name.
 */
export function chunkOf(plugin: string, path: string): string {
	return path === MAIN_FILE
		? plugin
		: `${plugin}/${path.replace(/\.lua$/, '').replaceAll('/', '.')}`;
}

/**
 * Writes a plugin's files into one text, to compare versions.
 * @param source Its main.lua.
 * @param files Its other files.
 * @returns The main.lua alone, or every file under its path.
 */
export function listing(source: string, files: PluginFiles = {}): string {
	return [
		source,
		...Object.keys(files)
			.toSorted()
			.map((path) => `-- ${path}\n${files[path]}`),
	].join('\n');
}

/**
 * Finds the file a chunk was loaded from.
 * @param plugin The plugin's id.
 * @param chunk The chunk's name.
 * @returns The path in the plugin, or undefined for a chunk of another addon.
 */
export function pathOf(plugin: string, chunk: string): string | undefined {
	if (chunk === plugin) {
		return MAIN_FILE;
	}

	return chunk.startsWith(`${plugin}/`)
		? `${chunk.slice(plugin.length + 1).replaceAll('.', '/')}.lua`
		: undefined;
}
