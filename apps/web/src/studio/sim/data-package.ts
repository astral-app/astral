export type ZipEntry = {
	name: string;
	method: number;
	compressedSize: number;
	size: number;
	offset: number;
};

export type PackageFiles = Record<string, string>;

const END_SIGNATURE = 0x06054b50;
const ZIP64_LOCATOR_SIGNATURE = 0x07064b50;
const ZIP64_END_SIGNATURE = 0x06064b50;
const CENTRAL_SIGNATURE = 0x02014b50;
const LOCAL_SIGNATURE = 0x04034b50;
const ZIP64_EXTRA = 0x0001;
const STORED = 0;
const DEFLATED = 8;
const END_SEARCH = 65_557;
const MOST_FILE_BYTES = 32 * 1024 * 1024;
const MOST_TOTAL_BYTES = 256 * 1024 * 1024;
const SATURATED_16 = 0xffff;
const SATURATED_32 = 0xffffffff;
const WANTED = [
	/^account\/user\.json$/,
	/^servers\/index\.json$/,
	/^servers\/[^/]+\/guild\.json$/,
	/^messages\/index\.json$/,
	/^messages\/[^/]+\/channel\.json$/,
	/^messages\/[^/]+\/messages\.(json|csv)$/,
];

/**
 * The path a package file is read under: lowercased, with any folder the package was zipped inside dropped.
 * @param name The entry's name in the zip.
 * @returns The path, or undefined when the studio does not read that file.
 */
export function wantedPath(name: string): string | undefined {
	const parts = name.toLowerCase().split('/');

	for (let start = 0; start < parts.length; start += 1) {
		const path = parts.slice(start).join('/');

		if (WANTED.some((pattern) => pattern.test(path))) {
			return path;
		}
	}

	return undefined;
}

function endOfDirectory(tail: DataView): number {
	for (let at = tail.byteLength - 22; at >= 0; at -= 1) {
		if (tail.getUint32(at, true) === END_SIGNATURE) {
			return at;
		}
	}

	return -1;
}

function zip64Sizes(view: DataView, at: number, length: number, entry: ZipEntry) {
	const end = at + length;
	let cursor = at;

	while (cursor + 4 <= end) {
		const id = view.getUint16(cursor, true);
		const size = view.getUint16(cursor + 2, true);
		let field = cursor + 4;

		if (id === ZIP64_EXTRA) {
			if (entry.size === SATURATED_32) {
				entry.size = Number(view.getBigUint64(field, true));
				field += 8;
			}

			if (entry.compressedSize === SATURATED_32) {
				entry.compressedSize = Number(view.getBigUint64(field, true));
				field += 8;
			}

			if (entry.offset === SATURATED_32) {
				entry.offset = Number(view.getBigUint64(field, true));
			}
		}

		cursor += 4 + size;
	}
}

/**
 * Reads the entries of a zip's central directory.
 * @param directory The bytes of the central directory.
 * @returns The entries.
 */
export function centralEntries(directory: DataView): ZipEntry[] {
	const decoder = new TextDecoder();
	const entries: ZipEntry[] = [];
	let at = 0;

	while (at + 46 <= directory.byteLength && directory.getUint32(at, true) === CENTRAL_SIGNATURE) {
		const nameLength = directory.getUint16(at + 28, true);
		const extraLength = directory.getUint16(at + 30, true);
		const commentLength = directory.getUint16(at + 32, true);
		const entry: ZipEntry = {
			name: decoder.decode(
				new Uint8Array(directory.buffer, directory.byteOffset + at + 46, nameLength),
			),
			method: directory.getUint16(at + 10, true),
			compressedSize: directory.getUint32(at + 20, true),
			size: directory.getUint32(at + 24, true),
			offset: directory.getUint32(at + 42, true),
		};
		zip64Sizes(directory, at + 46 + nameLength, extraLength, entry);
		entries.push(entry);
		at += 46 + nameLength + extraLength + commentLength;
	}

	return entries;
}

async function viewOf(file: Blob, start: number, end: number): Promise<DataView> {
	return new DataView(await file.slice(start, end).arrayBuffer());
}

async function directoryOf(file: Blob): Promise<DataView> {
	const tailStart = Math.max(0, file.size - END_SEARCH);
	const tail = await viewOf(file, tailStart, file.size);
	const end = endOfDirectory(tail);

	if (end < 0) {
		throw new Error('This is not a zip file.');
	}

	let size = tail.getUint32(end + 12, true);
	let offset = tail.getUint32(end + 16, true);
	const locator = end - 20;

	if (
		(offset === SATURATED_32 || tail.getUint16(end + 10, true) === SATURATED_16) &&
		locator >= 0 &&
		tail.getUint32(locator, true) === ZIP64_LOCATOR_SIGNATURE
	) {
		const zip64End = Number(tail.getBigUint64(locator + 8, true));
		const record = await viewOf(file, zip64End, zip64End + 56);

		if (record.getUint32(0, true) === ZIP64_END_SIGNATURE) {
			size = Number(record.getBigUint64(40, true));
			offset = Number(record.getBigUint64(48, true));
		}
	}

	return viewOf(file, offset, offset + size);
}

async function contentsOf(file: Blob, entry: ZipEntry): Promise<Uint8Array> {
	const header = await viewOf(file, entry.offset, entry.offset + 30);

	if (header.getUint32(0, true) !== LOCAL_SIGNATURE) {
		throw new Error(`Failed to read ${entry.name}: the zip is damaged.`);
	}

	const start = entry.offset + 30 + header.getUint16(26, true) + header.getUint16(28, true);
	const packed = file.slice(start, start + entry.compressedSize);

	if (entry.method === STORED) {
		return new Uint8Array(await packed.arrayBuffer());
	}

	const unpacked = packed.stream().pipeThrough(new DecompressionStream('deflate-raw'));

	return new Uint8Array(await new Response(unpacked).arrayBuffer());
}

/**
 * Reads the account, server and message files of a Discord data package, without loading the rest of the zip.
 * @param file The package, `package.zip` from Discord's data request.
 * @returns Each file's text by its lowercased path.
 */
export async function readDataPackage(file: Blob): Promise<PackageFiles> {
	const entries = centralEntries(await directoryOf(file));
	const decoder = new TextDecoder();
	const files: PackageFiles = {};
	let total = 0;

	for (const entry of entries) {
		const path = wantedPath(entry.name);

		if (
			!path ||
			entry.size > MOST_FILE_BYTES ||
			total + entry.size > MOST_TOTAL_BYTES ||
			(entry.method !== STORED && entry.method !== DEFLATED)
		) {
			continue;
		}

		files[path] = decoder.decode(await contentsOf(file, entry));
		total += entry.size;
	}

	return files;
}
