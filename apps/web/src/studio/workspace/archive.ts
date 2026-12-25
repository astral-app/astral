import { slug, zip, type ZipFile } from '~/studio/export';
import type { AddonKind } from '~/addons/types';
import type { BundleParts, PartKind } from '~/studio/builders/bundle-parts';
import type { Positions } from '~/studio/flow/scene';

import {
	addonsIn,
	readTheme,
	type AddonContent,
	type AddonFile,
	type BuiltAddon,
	type PartContents,
} from './addon-files';

const INDEX = 'collection.json';

type PartFolders = Partial<Record<PartKind, string>>;
type IndexEntry = {
	name: string;
	folder: string;
	kind?: AddonKind;
	positions?: Positions;
	/** The folders of the project's addons a bundle is made of. */
	parts?: PartFolders;
};
type ProjectIndex = {
	format: 'astral-collection';
	version: 1;
	name: string;
	plugins: IndexEntry[];
};
export type PackedAddon = {
	id?: string;
	kind: AddonKind;
	name: string;
	positions?: Positions;
	parts?: BundleParts;
	built: BuiltAddon;
};
export type ImportedAddon = AddonContent & {
	positions?: Positions;
	/** The addon's folder in a project's archive. */
	folder?: string;
};
export type Imported = {
	project?: string;
	addons: ImportedAddon[];
};

function uniqueFolders(names: string[]): string[] {
	const seen = new Map<string, number>();

	return names.map((name) => {
		const base = slug(name, 'addon');
		const count = seen.get(base) ?? 0;

		seen.set(base, count + 1);

		return count === 0 ? base : `${base}-${count + 1}`;
	});
}

function partFolders(
	parts: BundleParts | undefined,
	folderOf: Map<string, string>,
): PartFolders | undefined {
	return (
		parts &&
		Object.fromEntries(
			Object.entries(parts).flatMap(([kind, part]) => {
				const folder = folderOf.get(part.id);

				return folder ? [[kind, folder]] : [];
			}),
		)
	);
}

/**
 * Zips a project: an index, then a folder per addon with the files astral installs.
 * @param name The project's name.
 * @param addons Its addons, built.
 * @returns The zip archive.
 */
export function projectArchive(name: string, addons: PackedAddon[]): Blob {
	const folders = uniqueFolders(addons.map((addon) => addon.name));
	const folderOf = new Map(
		addons.flatMap(({ id }, index) => (id ? [[id, folders[index]] as const] : [])),
	);
	const files: ZipFile[] = addons.flatMap((addon, index) =>
		addon.built.files.map((file) => ({ ...file, name: `${folders[index]}/${file.name}` })),
	);
	const index: ProjectIndex = {
		format: 'astral-collection',
		version: 1,
		name,
		plugins: addons.map((addon, position) => ({
			name: addon.name,
			folder: folders[position],
			kind: addon.kind,
			positions: addon.positions,
			parts: partFolders(addon.parts, folderOf),
		})),
	};

	return zip([{ name: INDEX, text: `${JSON.stringify(index, null, '\t')}\n` }, ...files]);
}

/** Inflates one zip entry: stored entries pass through, deflated ones go through the browser. */
async function inflate(
	data: Uint8Array<ArrayBuffer>,
	method: number,
): Promise<Uint8Array<ArrayBuffer>> {
	if (method === 0) {
		return data;
	}

	if (method !== 8) {
		throw new Error(`unsupported compression method ${method}`);
	}

	const stream = new Blob([data]).stream().pipeThrough(new DecompressionStream('deflate-raw'));

	return new Uint8Array(await new Response(stream).arrayBuffer());
}

/** Finds the end of central directory record, searching back over a trailing comment. */
function endOfCentralDirectory(view: DataView): number {
	const last = Math.max(0, view.byteLength - 65557);

	for (let offset = view.byteLength - 22; offset >= last; offset -= 1) {
		if (view.getUint32(offset, true) === 0x06054b50) {
			return offset;
		}
	}

	throw new Error('not a zip archive');
}

/** A file in a zip archive, unpacked only when it's read. */
export type ZipEntry = { name: string; read: () => Promise<Uint8Array<ArrayBuffer>> };

/**
 * Lists the files in a zip archive.
 * @param buffer The archive's bytes.
 * @returns Each file's path and how to read it; folders are skipped.
 */
export function zipEntries(buffer: ArrayBuffer): ZipEntry[] {
	const view = new DataView(buffer);
	const bytes = new Uint8Array(buffer);
	const decoder = new TextDecoder();
	const end = endOfCentralDirectory(view);
	const count = view.getUint16(end + 10, true);
	let cursor = view.getUint32(end + 16, true);
	const entries: ZipEntry[] = [];

	for (let entry = 0; entry < count; entry += 1) {
		const method = view.getUint16(cursor + 10, true);
		const compressed = view.getUint32(cursor + 20, true);
		const nameLength = view.getUint16(cursor + 28, true);
		const extraLength = view.getUint16(cursor + 30, true);
		const commentLength = view.getUint16(cursor + 32, true);
		const local = view.getUint32(cursor + 42, true);
		const name = decoder.decode(bytes.subarray(cursor + 46, cursor + 46 + nameLength));

		if (!name.endsWith('/')) {
			entries.push({
				name,
				read: () => {
					const start =
						local +
						30 +
						view.getUint16(local + 26, true) +
						view.getUint16(local + 28, true);

					return inflate(bytes.slice(start, start + compressed), method);
				},
			});
		}

		cursor += 46 + nameLength + extraLength + commentLength;
	}

	return entries;
}

/**
 * Reads every file in a zip archive.
 * @param buffer The archive's bytes.
 * @returns Each file's path and bytes; folders are skipped.
 */
export async function unzip(buffer: ArrayBuffer): Promise<AddonFile[]> {
	const files: AddonFile[] = [];

	for (const { name, read } of zipEntries(buffer)) {
		files.push({ name, bytes: await read() });
	}

	return files;
}

function isIndex(value: unknown): value is ProjectIndex {
	if (typeof value !== 'object' || value === null) {
		return false;
	}

	const index = value as Partial<ProjectIndex>;

	return index.format === 'astral-collection' && Array.isArray(index.plugins);
}

/** Parses the archive's index, or nothing when it has none or it doesn't parse. */
function readIndex(file: AddonFile | undefined): ProjectIndex | undefined {
	try {
		const parsed: unknown = JSON.parse(file ? new TextDecoder().decode(file.bytes) : 'null');

		return isIndex(parsed) ? parsed : undefined;
	} catch {
		return undefined;
	}
}

function withFolders(contents: PartContents, folders: PartFolders): PartContents {
	return Object.fromEntries(
		Object.entries(contents).map(([kind, part]) => [
			kind,
			{ ...part, folder: folders[kind as PartKind] },
		]),
	);
}

function indexed(index: ProjectIndex, prefix: string, files: AddonFile[]): ImportedAddon[] {
	return index.plugins.flatMap((entry) => {
		const folder = `${prefix}${entry.folder}/`;
		const own = files.filter((file) => file.name.startsWith(folder));

		return addonsIn(own, entry.name, entry.kind).map((addon) => ({
			...addon,
			name: entry.name,
			positions: entry.positions,
			folder: entry.folder,
			...(addon.contents ? { contents: withFolders(addon.contents, entry.parts ?? {}) } : {}),
		}));
	});
}

/**
 * Reads unpacked files: a whole project when they carry its index, else every addon among them.
 * @param files Every file, by its path.
 * @param name The archive's name.
 * @returns What to add.
 */
export function readArchive(files: AddonFile[], name: string): Imported {
	const indexFile = files.find((file) => file.name.split('/').at(-1) === INDEX);
	const index = readIndex(indexFile);

	if (index && indexFile) {
		const prefix = indexFile.name.slice(0, -INDEX.length);

		return { project: index.name, addons: indexed(index, prefix, files) };
	}

	const addons = addonsIn(files, name);

	return addons.length > 1 ? { project: name, addons } : { addons };
}

/**
 * Reads a dropped or picked file: a plugin's `.lua`, a theme's `.toml`, or the zip of an addon or a project.
 * @param file The file to read.
 * @returns What to add.
 */
export async function readImport(file: File): Promise<Imported> {
	const name = file.name.replace(/\.(zip|lua|toml)$/i, '');

	if (/\.lua$/i.test(file.name)) {
		return { addons: [{ kind: 'plugin', name, source: await file.text(), files: [] }] };
	}

	if (/\.toml$/i.test(file.name)) {
		return { addons: [readTheme(await file.text(), name)] };
	}

	const imported = readArchive(await unzip(await file.arrayBuffer()), name);

	if (imported.addons.length === 0 && imported.project === undefined) {
		throw new Error('It holds no addon: no main.lua, manifest.toml or theme.');
	}

	return imported;
}
