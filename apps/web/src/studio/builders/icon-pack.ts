import { parseToml, stringifyToml, type TomlTable } from '~/studio/engine/tools';
import { slug, type ZipFile } from '~/studio/export';
import type { Recipe } from '~/studio/engine/rust/icon-recipe-recipe.gen';
import type { AddonFile } from '~/studio/workspace/addon-files';

export type PackedFile = { url: string; bytes: Uint8Array<ArrayBuffer>; type?: string };
export type IconAlias = { name: string; target: string };
export type IconPack = {
	name: string;
	version: string;
	description: string;
	icons: Record<string, PackedFile>;
	aliases: IconAlias[];
	recipe: Recipe | null;
};

type IconPackToml = Partial<Pick<IconPack, 'name' | 'version' | 'description'>> & {
	aliases?: Record<string, string>;
	recipe?: Recipe;
};

/** The icons the phone's icon preview lists first. */
export const PREVIEW_ROWS = [
	'ic_mana_settings',
	'ic_mana_bell',
	'ic_mana_lock',
	'ic_mana_paintbrush_thin',
	'ic_mana_puzzle_piece',
	'ic_mana_activities',
];

/**
 * An icon pack that replaces nothing.
 * @returns A fresh default pack.
 */
export function emptyIconPack(): IconPack {
	return {
		name: 'My Icons',
		version: '0.0.1',
		description: 'Made in the astral addon studio.',
		icons: {},
		aliases: [],
		recipe: null,
	};
}

/**
 * The icon a PNG replaces, from its file name.
 * @param fileName A name like ic_mana_bell@3x.png.
 * @returns The icon name, like ic_mana_bell.
 */
export function iconName(fileName: string): string {
	return fileName.replace(/\.png$/i, '').replace(/@\dx$/, '');
}

/**
 * Every icon the pack draws, aliases included, mapped to its image URL.
 * @param pack The icon pack.
 * @returns Icon name to blob URL.
 */
export function iconOverrides(pack: IconPack): Map<string, string> {
	const map = new Map(Object.entries(pack.icons).map(([name, entry]) => [name, entry.url]));

	for (const alias of pack.aliases) {
		const target = pack.icons[alias.target];

		if (alias.name && target) {
			map.set(alias.name, target.url);
		}
	}

	return map;
}

function recipeTable(recipe: Recipe): TomlTable {
	return JSON.parse(
		JSON.stringify(recipe, (_, value: unknown) => value ?? undefined),
	) as TomlTable;
}

function iconPackManifest(pack: IconPack): string {
	const table: TomlTable = {
		id: slug(pack.name, 'my-icons'),
		name: pack.name,
		description: pack.description,
		version: pack.version,
	};
	const aliases = Object.fromEntries(
		pack.aliases
			.filter((alias) => alias.name && alias.target)
			.map((alias) => [alias.name, alias.target]),
	);

	if (Object.keys(aliases).length > 0) {
		table.aliases = aliases;
	}

	if (pack.recipe) {
		table.recipe = recipeTable(pack.recipe);
	}

	table.authors = [{ name: 'you', id: '0' }];

	return stringifyToml(table);
}

/**
 * The files of the icon pack's zip: its manifest and a @3x PNG per icon.
 * @param pack The icon pack.
 * @returns The zip entries.
 */
export function iconPackFiles(pack: IconPack): ZipFile[] {
	const id = slug(pack.name, 'my-icons');
	const icons = Object.entries(pack.icons).map(([name, entry]) => ({
		name: `${id}/icons/${name}@3x.png`,
		bytes: entry.bytes,
	}));

	return [{ name: `${id}/manifest.toml`, text: iconPackManifest(pack) }, ...icons];
}

const IMAGE_TYPES: Record<string, string> = {
	png: 'image/png',
	webp: 'image/webp',
	gif: 'image/gif',
	jpeg: 'image/jpeg',
	jpg: 'image/jpeg',
};

/**
 * Wraps a saved or imported file so the studio can preview it.
 * @param name The file's name, for its type.
 * @param bytes Its contents.
 * @returns The bytes with a blob URL.
 */
export function packedFile(name: string, bytes: Uint8Array<ArrayBuffer>): PackedFile {
	const type = IMAGE_TYPES[name.split('.').at(-1)?.toLowerCase() ?? ''] ?? 'font/ttf';

	return { url: URL.createObjectURL(new Blob([bytes], { type })), bytes, type };
}

/**
 * Reads an icon pack back from its manifest and images.
 * @param source The manifest.
 * @param files The images, by their path in the pack.
 * @returns The pack.
 */
export function iconPackFrom(source: string, files: AddonFile[]): IconPack {
	const table = parseToml<IconPackToml>(source);
	const empty = emptyIconPack();

	return {
		name: table.name ?? empty.name,
		version: table.version ?? empty.version,
		description: table.description ?? empty.description,
		icons: Object.fromEntries(
			files
				.filter((file) => /^icons\/.*\.png$/i.test(file.name))
				.map((file) => [
					iconName(file.name.split('/').at(-1) ?? ''),
					packedFile(file.name, file.bytes),
				]),
		),
		aliases: Object.entries(table.aliases ?? {}).map(([name, target]) => ({ name, target })),
		recipe: table.recipe ?? null,
	};
}

/**
 * Reads a picked file into bytes and a blob URL to preview it.
 * @param file The file.
 * @param type The blob's MIME type.
 * @returns The bytes and the URL.
 */
export async function readFile(file: File, type: string): Promise<PackedFile> {
	const bytes = new Uint8Array(await file.arrayBuffer());

	return { url: URL.createObjectURL(new Blob([bytes], { type })), bytes, type };
}

/**
 * Opens the browser's file picker.
 * @param accept The accept filter.
 * @param multiple Whether more than one file can be picked.
 * @returns The picked files, empty when cancelled.
 */
export function pickFiles(accept: string, multiple: boolean): Promise<File[]> {
	return pick((input) => {
		input.accept = accept;
		input.multiple = multiple;
	});
}

/**
 * Opens the folder picker.
 * @returns Every file in the folder, none when it was cancelled.
 */
export function pickFolder(): Promise<File[]> {
	return pick((input) => {
		input.webkitdirectory = true;
	});
}

function pick(prepare: (input: HTMLInputElement) => void): Promise<File[]> {
	return new Promise((resolve) => {
		const input = document.createElement('input');

		input.type = 'file';
		prepare(input);
		input.addEventListener('change', () => resolve([...(input.files ?? [])]));
		input.addEventListener('cancel', () => resolve([]));
		input.click();
	});
}
