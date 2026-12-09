import type { Positions } from "../flow/scene.ts";
import { manifest, slug, zip, type ZipFile } from "../export.ts";
import type { Collection } from "./collections.svelte.ts";

const INDEX = "collection.json";

type IndexEntry = { name: string; folder: string; positions?: Positions };
type CollectionIndex = { format: "astral-collection"; version: 1; name: string; plugins: IndexEntry[] };
type UnzippedFile = { name: string; text: string };
export type ImportedCollection = { name: string; plugins: { name: string; source: string; positions?: Positions }[] };

function uniqueFolders(names: string[]): string[] {
	const seen = new Map<string, number>();
	return names.map((name) => {
		const base = slug(name);
		const count = seen.get(base) ?? 0;
		seen.set(base, count + 1);
		return count === 0 ? base : `${base}-${count + 1}`;
	});
}

export function collectionArchive(collection: Collection, api: string, permissions: (source: string) => string[]): Blob {
	const folders = uniqueFolders(collection.plugins.map((plugin) => plugin.name));
	const files: ZipFile[] = [];
	const entries: IndexEntry[] = [];
	collection.plugins.forEach((plugin, index) => {
		const folder = folders[index];
		files.push({ name: `${folder}/manifest.toml`, text: manifest({ name: plugin.name, api, permissions: permissions(plugin.source) }).text });
		files.push({ name: `${folder}/main.lua`, text: plugin.source });
		entries.push({ name: plugin.name, folder, positions: plugin.positions });
	});
	const index: CollectionIndex = { format: "astral-collection", version: 1, name: collection.name, plugins: entries };
	return zip([{ name: INDEX, text: `${JSON.stringify(index, null, "\t")}\n` }, ...files]);
}

async function inflate(data: Uint8Array<ArrayBuffer>, method: number): Promise<Uint8Array<ArrayBuffer>> {
	if (method === 0) return data;
	if (method !== 8) throw new Error(`unsupported compression method ${method}`);
	const stream = new Blob([data]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
	return new Uint8Array(await new Response(stream).arrayBuffer());
}

function endOfCentralDirectory(view: DataView): number {
	for (let offset = view.byteLength - 22; offset >= Math.max(0, view.byteLength - 65557); offset -= 1) {
		if (view.getUint32(offset, true) === 0x06054b50) return offset;
	}
	throw new Error("not a zip archive");
}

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
		const dataStart = local + 30 + view.getUint16(local + 26, true) + view.getUint16(local + 28, true);
		if (!name.endsWith("/")) files.push({ name, text: decoder.decode(await inflate(bytes.slice(dataStart, dataStart + compressed), method)) });
		cursor += 46 + nameLength + extraLength + commentLength;
	}
	return files;
}

function manifestName(text: string | undefined): string | undefined {
	return text?.match(/^name\s*=\s*"([^"]*)"/m)?.[1];
}

function isIndex(value: unknown): value is CollectionIndex {
	return typeof value === "object" && value !== null && (value as CollectionIndex).format === "astral-collection" && Array.isArray((value as CollectionIndex).plugins);
}

function readIndex(files: Map<string, string>, prefix: string): CollectionIndex | undefined {
	try {
		const parsed: unknown = JSON.parse(files.get(`${prefix}${INDEX}`) ?? "null");
		return isIndex(parsed) ? parsed : undefined;
	} catch {
		return undefined;
	}
}

function commonPrefix(names: string[]): string {
	const index = names.find((name) => name.endsWith(INDEX));
	return index ? index.slice(0, -INDEX.length) : "";
}

export async function readCollection(file: File): Promise<ImportedCollection> {
	const fallbackName = file.name.replace(/\.(zip|lua)$/i, "");
	if (/\.lua$/i.test(file.name)) return { name: fallbackName, plugins: [{ name: fallbackName, source: await file.text() }] };
	const files = new Map((await unzip(await file.arrayBuffer())).map((entry) => [entry.name, entry.text]));
	const prefix = commonPrefix([...files.keys()]);
	const index = readIndex(files, prefix);
	if (index) {
		const plugins = index.plugins.flatMap((entry) => {
			const source = files.get(`${prefix}${entry.folder}/main.lua`);
			return source === undefined ? [] : [{ name: entry.name, source, positions: entry.positions }];
		});
		return { name: index.name, plugins };
	}
	const plugins = [...files.keys()]
		.filter((name) => name.endsWith("main.lua"))
		.sort()
		.map((name) => {
			const folder = name.slice(0, -"main.lua".length);
			const folderName = folder.replace(/\/$/, "").split("/").pop() || fallbackName;
			return { name: manifestName(files.get(`${folder}manifest.toml`)) ?? folderName, source: files.get(name) ?? "" };
		});
	return { name: fallbackName, plugins };
}
