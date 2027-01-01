import type { AddonKind, Author } from '~/addons/types';
import { manifest, slug, type ZipFile } from '~/studio/export';
import { PART_KINDS, type BundleParts, type PartKind } from '~/studio/builders/bundle-parts';
import { SHADER_FILE } from '~/studio/builders/shader';
import { neededApi, parseToml, stringifyToml, type TomlTable } from '~/studio/engine/tools';

import {
	creditedAuthors,
	detailsIn,
	isPlaceholder,
	mergedAuthors,
	type PluginDetails,
} from './plugin-details';
import { pathProblem, pluginCode, pluginFiles, type PluginFiles } from './plugin-files';
import { pluginMedia } from './plugin-media';

export type AddonFile = { name: string; bytes: Uint8Array<ArrayBuffer> };

export type AddonContent = {
	kind: AddonKind;
	name: string;
	source: string;
	files: AddonFile[];
	/** A plugin's files beside its main.lua. */
	modules?: PluginFiles;
	/** What a plugin's manifest says beside its name, authors and code. */
	details?: PluginDetails;
	authors?: Author[];
	/** The saved addons a bundle is made of. */
	parts?: BundleParts;
	/** What a bundle's parts hold. */
	contents?: PartContents;
};
export type PartContent = AddonContent & {
	kind: PartKind;
	/** The saved addon this part is, when it is one. */
	id?: string;
	/** The folder of a project's archive that holds this part as an addon of its own. */
	folder?: string;
};
export type PartContents = Partial<Record<PartKind, PartContent>>;
export type BuildOptions = {
	id?: string;
	description?: string;
	/** Whoever is signed in, credited beside the authors. */
	author?: Author;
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
	shader: 'my-shader',
	bundle: 'my-bundle',
};

const MANIFEST = 'manifest.toml';
const BUNDLE_THEME = 'theme.toml';
const MAC_COMPANION = /(^|\/)(__MACOSX\/|\._[^/]*$|\.DS_Store$)/;
const PACK_FILES = /^((icons|fonts|emoji|animated|sounds)\/|shader\.wgsl$)/;

export const CATALOG_FOLDERS: Record<AddonKind, string> = {
	plugin: 'packages/addons/plugins',
	theme: 'packages/addons/themes',
	'icon-pack': 'packages/addons/icon-packs',
	'font-pack': 'packages/addons/font-packs',
	'emoji-pack': 'packages/addons/emoji-packs',
	'sound-pack': 'packages/addons/sound-packs',
	shader: 'packages/addons/shaders',
	bundle: 'packages/addons/bundles',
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
 * The folder an addon is published in.
 * @param id Its ID.
 * @param name Its name.
 * @returns The folder's name.
 */
export function folderName(id: string, name: string): string {
	return slug(id.replace(/^astral\./, ''), slug(name));
}

/**
 * Reads a text out of a manifest.
 * @param value What the manifest holds.
 * @returns The text, empty when it's something else.
 */
export function textIn(value: unknown): string {
	return typeof value === 'string' ? value : '';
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
 * A bundle's parts as its folder holds them, all under the bundle's ID, which is how astral keeps them from clashing.
 */
function partFiles(contents: PartContents, id: string, author?: Author): ZipFile[] {
	return PART_KINDS.flatMap((kind) => {
		const part = contents[kind];

		if (!part) {
			return [];
		}

		const { main, files } = buildAddon(part, { id, author, permissions: () => [] });

		return files.map((file) => ({
			...file,
			name: kind !== 'theme' ? `${kind}/${file.name}` : file.name.replace(main, BUNDLE_THEME),
		}));
	});
}

/**
 * The files an addon ships as, the way astral installs it.
 * @param content The addon.
 * @param options The ID and description to publish under, and how to read a plugin's permissions.
 * @returns Its ID, the name of the file that holds its source, and every file by its path in the folder.
 */
export function buildAddon(content: AddonContent, options: BuildOptions): BuiltAddon {
	const { kind, name, source } = content;
	const { author } = options;

	if (kind === 'plugin') {
		const modules = content.modules ?? {};
		const code = pluginCode(source, modules);
		const built = manifest({
			name,
			id: options.id,
			description: options.description,
			api: neededApi(code),
			permissions: options.permissions(code),
			details: content.details,
			authors: content.authors,
			author,
		});

		return {
			id: built.id,
			main: 'main.lua',
			files: [
				{ name: 'manifest.toml', text: built.text },
				{ name: 'main.lua', text: source },
				...Object.entries(modules).map(([path, text]) => ({ name: path, text })),
				...content.files,
			],
		};
	}

	const table: TomlTable = parseToml(source);
	const id = options.id ?? slug(name, FALLBACK_IDS[kind]);
	const text = stringifyToml({
		...table,
		...(kind === 'theme' ? { colors: table.colors ?? {} } : {}),
		id,
		name,
		...(options.description === undefined ? {} : { description: options.description }),
		authors: creditedAuthors(mergedAuthors(content.authors ?? [], authorsIn(table)), author),
	});
	const main = kind === 'theme' ? `${id}.toml` : 'manifest.toml';

	return {
		id,
		main,
		files: [
			{ name: main, text },
			...content.files,
			...partFiles(content.contents ?? {}, id, author),
		],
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

	if (names.includes(SHADER_FILE)) {
		return 'shader';
	}

	return has('icons/') || table.aliases ? 'icon-pack' : undefined;
}

function isPack(kind: AddonKind): boolean {
	return kind.endsWith('-pack') || kind === 'shader';
}

function isBundle(names: string[]): boolean {
	const parts = [BUNDLE_THEME, ...PART_KINDS.map((kind) => `${kind}/${MANIFEST}`)];

	return !names.includes('main.lua') && names.some((name) => parts.includes(name));
}

function authorsIn(table: TomlTable): Author[] {
	const authors: unknown = table.authors;

	return Array.isArray(authors)
		? authors.filter(
				(author): author is Author =>
					typeof author?.name === 'string' &&
					typeof author.id === 'string' &&
					!isPlaceholder(author as Author),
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

function inside(files: AddonFile[], folder: string): AddonFile[] {
	return files
		.filter((file) => file.name.startsWith(folder))
		.map((file) => ({ ...file, name: file.name.slice(folder.length) }));
}

function readPack(
	kind: AddonKind,
	source: string,
	files: AddonFile[],
	fallback: string,
): AddonContent {
	const table = parseToml(source);

	return {
		kind,
		name: nameIn(table, fallback),
		source,
		files: files.filter((file) => PACK_FILES.test(file.name)),
		authors: authorsIn(table),
	};
}

function readPart(kind: PartKind, files: AddonFile[], fallback: string): PartContent | undefined {
	const own = kind === 'theme' ? files : inside(files, `${kind}/`);
	const main = kind === 'theme' ? BUNDLE_THEME : MANIFEST;
	const file = own.find((entry) => entry.name === main);

	if (!file) {
		return undefined;
	}

	const source = new TextDecoder().decode(file.bytes);

	return kind === 'theme'
		? { ...readTheme(source, fallback), kind }
		: { ...readPack(kind, source, own, fallback), kind };
}

function readBundle(source: string, files: AddonFile[], fallback: string): AddonContent {
	const bundle = readPack('bundle', source, [], fallback);
	const contents: PartContents = {};

	for (const kind of PART_KINDS) {
		const part = readPart(kind, files, bundle.name);

		if (part) {
			contents[kind] = part;
		}
	}

	return { ...bundle, contents };
}

/**
 * Finds every addon among unpacked files: plugins by their main.lua, bundles by the parts beside their manifest,
 * packs by their manifest and themes by their TOML.
 * @param unpacked Every file, by its path; those a Mac adds to its zips are skipped.
 * @param fallback The name for an addon at the top that declares none.
 * @param known What a manifest describes when its files don't tell, such as a pack with nothing in it.
 * @returns The addons, in path order.
 */
export function addonsIn(
	unpacked: AddonFile[],
	fallback: string,
	known?: AddonKind,
): AddonContent[] {
	const files = unpacked.filter((file) => !MAC_COMPANION.test(file.name));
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
	const bundles = files
		.filter((file) => file.name === MANIFEST || file.name.endsWith(`/${MANIFEST}`))
		.map((file) => folderOf(file.name))
		.filter((folder) => isBundle(inside(files, folder).map((file) => file.name)));
	const inBundle = (path: string) =>
		bundles.some((bundle) => path.startsWith(bundle) && path !== `${bundle}${MANIFEST}`);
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
		if (inPlugin(file.name) || inBundle(file.name)) {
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
					files: pluginMedia(inside(files, folder)),
					modules: modulesIn(folder),
					details: detailsIn(table),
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

		const own = inside(files, folder).filter((entry) => entry.name !== MANIFEST);
		const names = own.map((entry) => entry.name);
		const source = decoder.decode(file.bytes);

		if (names.includes('main.lua')) {
			return [];
		}

		if (isBundle(names) || known === 'bundle') {
			return [readBundle(source, own, folderName(folder))];
		}

		const kind =
			packKind(parseToml(source), names) ?? (known && isPack(known) ? known : undefined);

		return kind ? [readPack(kind, source, own, folderName(folder))] : [];
	});
}
