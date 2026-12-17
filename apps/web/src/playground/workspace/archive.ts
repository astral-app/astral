import { manifest, slug, zip, type ZipFile } from '~/playground/export';
import type { Author } from '~/addons/types';
import type { Positions } from '~/playground/flow/scene';

import type { Collection } from './collections';

const INDEX = 'collection.json';

type IndexEntry = { name: string; folder: string; positions?: Positions; authors?: Author[] };
type CollectionIndex = {
	format: 'astral-collection';
	version: 1;
	name: string;
	plugins: IndexEntry[];
};
type UnzippedFile = { name: string; text: string };
export type ImportedPlugin = {
	name: string;
	source: string;
	positions?: Positions;
	authors?: Author[];
};
export type ImportedCollection = { name: string; plugins: ImportedPlugin[] };

/** Slugs each name into a folder, numbering repeats so no two plugins share one. */
function uniqueFolders(names: string[]): string[] {
	const seen = new Map<string, number>();

	return names.map((name) => {
		const base = slug(name);
		const count = seen.get(base) ?? 0;

		seen.set(base, count + 1);

		return count === 0 ? base : `${base}-${count + 1}`;
	});
}

/**
 * Zips a collection: an index, then a folder per plugin with its manifest and source.
 * @param collection The collection to pack.
 * @param api Reads the oldest addon API a plugin's source works with.
 * @param permissions Reads the permissions a plugin's source needs.
 * @returns The zip archive.
 */
export function collectionArchive(
	collection: Collection,
	api: (source: string) => string,
	permissions: (source: string) => string[],
): Blob {
	const folders = uniqueFolders(collection.plugins.map((plugin) => plugin.name));
	const files: ZipFile[] = [];
	const entries: IndexEntry[] = [];

	for (const [index, plugin] of collection.plugins.entries()) {
		const folder = folders[index];
		const text = manifest({
			name: plugin.name,
			api: api(plugin.source),
			permissions: permissions(plugin.source),
			authors: plugin.authors,
		}).text;

		files.push({ name: `${folder}/manifest.toml`, text });
		files.push({ name: `${folder}/main.lua`, text: plugin.source });
		entries.push({
			name: plugin.name,
			folder,
			positions: plugin.positions,
			authors: plugin.authors,
		});
	}

	const index: CollectionIndex = {
		format: 'astral-collection',
		version: 1,
		name: collection.name,
		plugins: entries,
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
 * Reads every file in a zip archive as text.
 * @param buffer The archive's bytes.
 * @returns Each file's path and text; folders are skipped.
 */
export async function unzip(buffer: ArrayBuffer): Promise<UnzippedFile[]> {
	const view = new DataView(buffer);
	const bytes = new Uint8Array(buffer);
	const decoder = new TextDecoder();
	const end = endOfCentralDirectory(view);
	const count = view.getUint16(end + 10, true);
	let cursor = view.getUint32(end + 16, true);
	const files: UnzippedFile[] = [];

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
			const data = await inflate(bytes.slice(dataStart, dataStart + compressed), method);

			files.push({ name, text: decoder.decode(data) });
		}

		cursor += 46 + nameLength + extraLength + commentLength;
	}

	return files;
}

/** The `name` a manifest declares, if any. */
function manifestName(text: string | undefined): string | undefined {
	return text?.match(/^name\s*=\s*"([^"]*)"/m)?.[1];
}

/** True for a parsed `collection.json` this playground wrote. */
function isIndex(value: unknown): value is CollectionIndex {
	if (typeof value !== 'object' || value === null) {
		return false;
	}

	const index = value as Partial<CollectionIndex>;

	return index.format === 'astral-collection' && Array.isArray(index.plugins);
}

/** Parses the archive's index, or nothing when it has none or it doesn't parse. */
function isAuthor(value: unknown): value is Author {
	return (
		typeof value === 'object' &&
		value !== null &&
		typeof (value as Author).name === 'string' &&
		typeof (value as Author).id === 'string'
	);
}

function authorsOf(value: unknown): Author[] | undefined {
	return Array.isArray(value) ? value.filter(isAuthor) : undefined;
}

function readIndex(files: Map<string, string>, prefix: string): CollectionIndex | undefined {
	try {
		const parsed: unknown = JSON.parse(files.get(`${prefix}${INDEX}`) ?? 'null');

		return isIndex(parsed) ? parsed : undefined;
	} catch {
		return undefined;
	}
}

/** The folder the index sits in, for archives zipped with a top-level folder. */
function commonPrefix(names: string[]): string {
	const index = names.find((name) => name.endsWith(INDEX));

	return index ? index.slice(0, -INDEX.length) : '';
}

/**
 * Reads a dropped or picked file as a collection: a single `.lua` plugin, or a zip with or without an index.
 * @param file The file to read.
 * @returns The collection's name and plugins.
 */
export async function readCollection(file: File): Promise<ImportedCollection> {
	const fallbackName = file.name.replace(/\.(zip|lua)$/i, '');

	if (/\.lua$/i.test(file.name)) {
		return { name: fallbackName, plugins: [{ name: fallbackName, source: await file.text() }] };
	}

	const unzipped = await unzip(await file.arrayBuffer());
	const files = new Map(unzipped.map((entry) => [entry.name, entry.text]));
	const prefix = commonPrefix([...files.keys()]);
	const index = readIndex(files, prefix);

	if (index) {
		const plugins = index.plugins.flatMap((entry) => {
			const source = files.get(`${prefix}${entry.folder}/main.lua`);

			return source === undefined
				? []
				: [
						{
							name: entry.name,
							source,
							positions: entry.positions,
							authors: authorsOf(entry.authors),
						},
					];
		});

		return { name: index.name, plugins };
	}

	const plugins = [...files.keys()]
		.filter((name) => name.endsWith('main.lua'))
		.sort()
		.map((name) => {
			const folder = name.slice(0, -'main.lua'.length);
			const folderName = folder.replace(/\/$/, '').split('/').pop() || fallbackName;
			const declared = manifestName(files.get(`${folder}manifest.toml`));

			return { name: declared ?? folderName, source: files.get(name) ?? '' };
		});

	return { name: fallbackName, plugins };
}
