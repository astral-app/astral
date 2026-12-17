import { slug, zip, type ZipFile } from '~/playground/export';
import type { AddonKind } from '~/addons/types';
import type { Positions } from '~/playground/flow/scene';

import {
	addonsIn,
	readTheme,
	type AddonContent,
	type AddonFile,
	type BuiltAddon,
} from './addon-files';

const INDEX = 'collection.json';

type IndexEntry = { name: string; folder: string; kind?: AddonKind; positions?: Positions };
type ProjectIndex = {
	format: 'astral-collection';
	version: 1;
	name: string;
	plugins: IndexEntry[];
};
export type PackedAddon = {
	kind: AddonKind;
	name: string;
	positions?: Positions;
	built: BuiltAddon;
};
export type ImportedAddon = AddonContent & { positions?: Positions };
export type Imported = {
	/** The project's name when the archive is a whole project, else the addons join the open one. */
	project?: string;
	addons: ImportedAddon[];
};

/** Slugs each name into a folder, numbering repeats so no two addons share one. */
function uniqueFolders(names: string[]): string[] {
	const seen = new Map<string, number>();

	return names.map((name) => {
		const base = slug(name, 'addon');
		const count = seen.get(base) ?? 0;

		seen.set(base, count + 1);

		return count === 0 ? base : `${base}-${count + 1}`;
	});
}

/**
 * Zips a project: an index, then a folder per addon with the files astral installs.
 * @param name The project's name.
 * @param addons Its addons, built.
 * @returns The zip archive.
 */
export function projectArchive(name: string, addons: PackedAddon[]): Blob {
	const folders = uniqueFolders(addons.map((addon) => addon.name));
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

/**
 * Reads every file in a zip archive.
 * @param buffer The archive's bytes.
 * @returns Each file's path and bytes; folders are skipped.
 */
export async function unzip(buffer: ArrayBuffer): Promise<AddonFile[]> {
	const view = new DataView(buffer);
	const bytes = new Uint8Array(buffer);
	const decoder = new TextDecoder();
	const end = endOfCentralDirectory(view);
	const count = view.getUint16(end + 10, true);
	let cursor = view.getUint32(end + 16, true);
	const files: AddonFile[] = [];

	for (let entry = 0; entry < count; entry += 1) {
		const method = view.getUint16(cursor + 10, true);
		const compressed = view.getUint32(cursor + 20, true);
		const nameLength = view.getUint16(cursor + 28, true);
		const extraLength = view.getUint16(cursor + 30, true);
		const commentLength = view.getUint16(cursor + 32, true);
		const local = view.getUint32(cursor + 42, true);
		const name = decoder.decode(bytes.subarray(cursor + 46, cursor + 46 + nameLength));
		const dataStart =
			local + 30 + view.getUint16(local + 26, true) + view.getUint16(local + 28, true);

		if (!name.endsWith('/')) {
			files.push({
				name,
				bytes: await inflate(bytes.slice(dataStart, dataStart + compressed), method),
			});
		}

		cursor += 46 + nameLength + extraLength + commentLength;
	}

	return files;
}

/** True for a parsed `collection.json` this studio wrote. */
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

function indexed(index: ProjectIndex, prefix: string, files: AddonFile[]): ImportedAddon[] {
	return index.plugins.flatMap((entry) => {
		const folder = `${prefix}${entry.folder}/`;
		const own = files.filter((file) => file.name.startsWith(folder));

		return addonsIn(own, entry.name).map((addon) => ({
			...addon,
			name: entry.name,
			positions: entry.positions,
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
