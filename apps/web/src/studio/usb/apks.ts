/** One APK to install. */
export type Apk = { name: string; size: number; open: () => Promise<ReadableStream<Uint8Array>> };

type Entry = { name: string; method: number; packed: number; size: number; at: number };

const END_SIGNATURE = 0x06054b50;
const ENTRY_SIGNATURE = 0x02014b50;
const END_SIZE = 22;
const LONGEST_COMMENT = 0xffff;
const ENTRY_HEADER = 46;
const LOCAL_HEADER = 30;
const STORED = 0;
const DEFLATED = 8;

async function viewOf(blob: Blob): Promise<DataView<ArrayBuffer>> {
	return new DataView(await blob.arrayBuffer());
}

async function directoryOf(file: Blob): Promise<{ view: DataView<ArrayBuffer>; count: number }> {
	const tail = await viewOf(file.slice(-(END_SIZE + LONGEST_COMMENT)));

	for (let at = tail.byteLength - END_SIZE; at >= 0; at -= 1) {
		if (tail.getUint32(at, true) === END_SIGNATURE) {
			const size = tail.getUint32(at + 12, true);
			const start = tail.getUint32(at + 16, true);

			return {
				view: await viewOf(file.slice(start, start + size)),
				count: tail.getUint16(at + 10, true),
			};
		}
	}

	throw new Error('This file is not an APKS bundle, or its download stopped halfway.');
}

async function entriesOf(file: Blob): Promise<Entry[]> {
	const { view, count } = await directoryOf(file);
	const entries: Entry[] = [];
	let at = 0;

	while (entries.length < count && view.getUint32(at, true) === ENTRY_SIGNATURE) {
		const nameLength = view.getUint16(at + 28, true);
		const extras = view.getUint16(at + 30, true) + view.getUint16(at + 32, true);
		const name = new Uint8Array(view.buffer, at + ENTRY_HEADER, nameLength);

		entries.push({
			name: new TextDecoder().decode(name),
			method: view.getUint16(at + 10, true),
			packed: view.getUint32(at + 20, true),
			size: view.getUint32(at + 24, true),
			at: view.getUint32(at + 42, true),
		});
		at += ENTRY_HEADER + nameLength + extras;
	}

	return entries;
}

async function openEntry(file: Blob, entry: Entry): Promise<ReadableStream<Uint8Array>> {
	const header = await viewOf(file.slice(entry.at, entry.at + LOCAL_HEADER));
	const start = entry.at + LOCAL_HEADER + header.getUint16(26, true) + header.getUint16(28, true);
	const packed = file.slice(start, start + entry.packed).stream();

	return entry.method === DEFLATED
		? packed.pipeThrough(new DecompressionStream('deflate-raw'))
		: packed;
}

/**
 * The APKs in a file a person chose: the parts of an APKS bundle, or the one APK it is.
 * @param file The file.
 * @returns The APKs.
 */
export async function apksIn(file: File): Promise<Apk[]> {
	if (file.name.endsWith('.apk')) {
		return [{ name: file.name, size: file.size, open: async () => file.stream() }];
	}

	const apks = (await entriesOf(file)).filter(
		({ name, method }) => name.endsWith('.apk') && (method === STORED || method === DEFLATED),
	);

	if (apks.length === 0) {
		throw new Error('This file holds no APK. Choose astral.apks from the newest release.');
	}

	return apks.map((entry) => ({
		name: entry.name,
		size: entry.size,
		open: () => openEntry(file, entry),
	}));
}
