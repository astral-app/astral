import type { AddonKind, Author } from '~/addons/types';
import { manifest, slug, STUDIO_AUTHOR, type ZipFile } from '~/studio/export';
import { neededApi, parseToml, stringifyToml, type TomlTable } from '~/studio/engine/tools';

import { pathProblem, pluginCode, pluginFiles, type PluginFiles } from './plugin-files';

export type AddonFile = { name: string; bytes: Uint8Array<ArrayBuffer> };

export type AddonContent = {
	kind: AddonKind;
	name: string;
	source: string;
	files: AddonFile[];
	/** A plugin's files beside its main.lua. */
	modules?: PluginFiles;
	authors?: Author[];
};
export type BuildOptions = {
	id?: string;
	description?: string;
	permissions: (source: string) => string[];
};
export type BuiltAddon = { id: string; main: string; files: ZipFile[] };

const FALLBACK_IDS: Record<AddonKind, string> = {
	plugin: 'my-plugin',
	theme: 'my-theme',
	'icon-pack': 'my-icons',
	'font-pack': 'my-font',
	'emoji-pack': 'my-emoji',
	'sound-pack': 'my-sounds',
};

export const CATALOG_FOLDERS: Record<AddonKind, string> = {
	plugin: 'packages/addons/plugins',
	theme: 'packages/addons/themes',
	'icon-pack': 'packages/addons/icon-packs',
	'font-pack': 'packages/addons/font-packs',
	'emoji-pack': 'packages/addons/emoji-packs',
	'sound-pack': 'packages/addons/sound-packs',
};

/**
 * The ID an addon is published under when its author picks none.
 * @param kind What it is.
 * @param name Its name.
 * @returns The ID.
 */
export function addonId(kind: AddonKind, name: string): string {
	const id = slug(name, FALLBACK_IDS[kind]);

	return kind === 'plugin' ? `astral.${id}` : id;
}

/**
 * Puts a name into a source that carries one: a theme's TOML or a pack's manifest.
 * @param kind What the addon is.
 * @param source Its source.
 * @param name The new name.
 * @returns The source under that name; a plugin's code comes back as it was.
 */
export function renamedSource(kind: AddonKind, source: string, name: string): string {
	if (kind === 'plugin') {
		return source;
	}

	return stringifyToml({ ...parseToml(source), id: slug(name, FALLBACK_IDS[kind]), name });
}

/**
 * The files an addon ships as, the way astral installs it.
 * @param content The addon.
 * @param options The ID and description to publish under, and how to read a plugin's permissions.
 * @returns Its ID, the name of the file that holds its source, and every file by its path in the folder.
 */
export function buildAddon(content: AddonContent, options: BuildOptions): BuiltAddon {
	const { kind, name, source } = content;

	if (kind === 'plugin') {
		const modules = content.modules ?? {};
		const code = pluginCode(source, modules);
		const built = manifest({
			name,
			id: options.id,
			description: options.description,
			api: neededApi(code),
			permissions: options.permissions(code),
			authors: content.authors,
		});

		return {
			id: built.id,
			main: 'main.lua',
			files: [
				{ name: 'manifest.toml', text: built.text },
				{ name: 'main.lua', text: source },
				...Object.entries(modules).map(([path, text]) => ({ name: path, text })),
			],
		};
	}

	const table: TomlTable = parseToml(source);
	const id = options.id ?? slug(name, FALLBACK_IDS[kind]);
	const text = stringifyToml({
		...table,
		id,
		name,
		...(options.description === undefined ? {} : { description: options.description }),
		authors: [...(content.authors ?? []), STUDIO_AUTHOR],
	});
	const main = kind === 'theme' ? `${id}.toml` : 'manifest.toml';

	return {
		id,
		main,
		files: [{ name: main, text }, ...content.files],
	};
}

function folderOf(path: string): string {
	return path.slice(0, path.lastIndexOf('/') + 1);
}

function packKind(table: TomlTable, names: string[]): AddonKind | undefined {
	const has = (folder: string) => names.some((name) => name.startsWith(folder));

	if (has('emoji/') || has('animated/')) {
		return 'emoji-pack';
	}

	if (has('fonts/') || table.faces) {
		return 'font-pack';
	}

	if (has('sounds/')) {
		return 'sound-pack';
	}

	return has('icons/') || table.aliases ? 'icon-pack' : undefined;
}

function authorsIn(table: TomlTable): Author[] {
	const authors: unknown = table.authors;

	return Array.isArray(authors)
		? authors.filter(
				(author): author is Author =>
					typeof author?.name === 'string' &&
					typeof author.id === 'string' &&
					author.id !== STUDIO_AUTHOR.id,
			)
		: [];
}

function nameIn(table: TomlTable, fallback: string): string {
	return typeof table.name === 'string' && table.name ? table.name : fallback;
}

/**
 * Reads a theme's TOML file as an addon.
 * @param source The file's text.
 * @param fallback The name to use when it declares none.
 * @returns The theme.
 */
export function readTheme(source: string, fallback: string): AddonContent {
	const table = parseToml(source);

	return {
		kind: 'theme',
		name: nameIn(table, fallback),
		source,
		files: [],
		authors: authorsIn(table),
	};
}

/**
 * Finds every addon among unpacked files: plugins by their main.lua, packs by their manifest and themes by their TOML.
 * @param files Every file, by its path.
 * @param fallback The name for an addon at the top that declares none.
 * @returns The addons, in path order.
 */
export function addonsIn(files: AddonFile[], fallback: string): AddonContent[] {
	const decoder = new TextDecoder();
	const sorted = [...files].sort((first, second) => (first.name < second.name ? -1 : 1));
	const text = (name: string) => {
		const file = files.find((entry) => entry.name === name);

		return file && decoder.decode(file.bytes);
	};
	const folderName = (folder: string) => folder.split('/').at(-2) || fallback;
	const plugins = files
		.filter((file) => file.name === 'main.lua' || file.name.endsWith('/main.lua'))
		.map((file) => folderOf(file.name));
	const inPlugin = (path: string) =>
		plugins.some((plugin) => path.startsWith(plugin) && folderOf(path) !== plugin);
	const modulesIn = (folder: string) =>
		pluginFiles(
			Object.fromEntries(
				files
					.filter((file) => file.name.startsWith(folder))
					.map((file) => [file.name.slice(folder.length), file])
					.filter(([path]) => pathProblem(path as string) === undefined)
					.map(([path, file]) => [path, decoder.decode((file as AddonFile).bytes)]),
			),
		);

	return sorted.flatMap((file): AddonContent[] => {
		if (inPlugin(file.name)) {
			return [];
		}

		const folder = folderOf(file.name);
		const base = file.name.slice(folder.length);
		const manifestText = text(`${folder}manifest.toml`);

		if (base === 'main.lua') {
			const table = manifestText ? parseToml(manifestText) : {};

			return [
				{
					kind: 'plugin',
					name: nameIn(table, folderName(folder)),
					source: decoder.decode(file.bytes),
					files: [],
					modules: modulesIn(folder),
					authors: authorsIn(table),
				},
			];
		}

		if (!base.endsWith('.toml')) {
			return [];
		}

		if (base !== 'manifest.toml') {
			return manifestText ? [] : [readTheme(decoder.decode(file.bytes), folderName(folder))];
		}

		const own = files
			.filter((entry) => entry !== file && entry.name.startsWith(folder))
			.map((entry) => ({ ...entry, name: entry.name.slice(folder.length) }));
		const source = decoder.decode(file.bytes);
		const table = parseToml(source);
		const kind = own.some((entry) => entry.name === 'main.lua')
			? undefined
			: packKind(
					table,
					own.map((entry) => entry.name),
				);

		return kind
			? [
					{
						kind,
						name: nameIn(table, folderName(folder)),
						source,
						files: own.filter((entry) =>
							/^(icons|fonts|emoji|animated|sounds)\//.test(entry.name),
						),
						authors: authorsIn(table),
					},
				]
			: [];
	});
}
