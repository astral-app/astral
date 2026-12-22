import {
	Directory,
	type Fd,
	File,
	Inode,
	OpenDirectory,
	OpenFile,
	type PreopenDirectory,
} from '@bjorn3/browser_wasi_shim';

type NodeRecord = { path: string; ino: string; directory: boolean; offset: number; length: number };
type FdRecord = { path: string; directory: boolean; position: string } | null;
type Header = {
	nodes: NodeRecord[];
	fds: FdRecord[];
	screens: string[];
	booted: unknown;
	nextIno: string;
	memoryLength: number;
};

export type PhoneSnapshot = {
	memory: Uint8Array;
	files: Directory;
	fds: (preopen: PreopenDirectory) => (Fd | undefined)[];
	screens: string[];
	booted: unknown;
};

const FOLDER = 'phone-snapshots';
const KEPT_SNAPSHOTS = 4;
const RESERVED_FDS = 4;
const encoder = new TextEncoder();
const decoder = new TextDecoder();

type InodeCounter = { next_ino: bigint };

function walk(
	directory: Directory,
	prefix: string,
	visit: (path: string, entry: Directory | File) => void,
) {
	for (const [name, entry] of directory.contents) {
		if (entry instanceof Directory || entry instanceof File) {
			const path = `${prefix}${name}`;

			visit(path, entry);

			if (entry instanceof Directory) {
				walk(entry, `${path}/`, visit);
			}
		}
	}
}

function describeFd(fd: Fd | undefined, paths: Map<unknown, string>, root: Directory): FdRecord {
	if (fd instanceof OpenFile) {
		const path = paths.get(fd.file);

		return path === undefined
			? null
			: { path, directory: false, position: String(fd.file_pos) };
	}

	if (fd instanceof OpenDirectory) {
		const path = fd.dir.contents === root.contents ? '' : paths.get(fd.dir);

		return path === undefined ? null : { path, directory: true, position: '0' };
	}

	return null;
}

/**
 * Packs the phone's memory, files and open descriptors into one buffer.
 * @param memory The engine's linear memory, between calls.
 * @param root The phone's file system.
 * @param fds The WASI descriptor table.
 * @param screens The captured screens already loaded into memory.
 * @param booted What the boot returned.
 * @returns The packed snapshot.
 */
export function packSnapshot(
	memory: Uint8Array,
	root: Directory,
	fds: (Fd | undefined)[],
	screens: string[],
	booted: unknown,
): Uint8Array<ArrayBuffer> {
	const nodes: NodeRecord[] = [];
	const chunks: Uint8Array[] = [];
	const paths = new Map<unknown, string>();
	let offset = 0;

	walk(root, '', (path, entry) => {
		paths.set(entry, path);

		const data = entry instanceof File ? entry.data : new Uint8Array();

		nodes.push({
			path,
			ino: String(entry.ino),
			directory: entry instanceof Directory,
			offset,
			length: data.length,
		});
		chunks.push(data);
		offset += data.length;
	});

	const header: Header = {
		nodes,
		fds: fds.slice(RESERVED_FDS).map((fd) => describeFd(fd, paths, root)),
		screens,
		booted,
		nextIno: String((Inode as unknown as InodeCounter).next_ino),
		memoryLength: memory.length,
	};
	const headerBytes = encoder.encode(JSON.stringify(header));
	const packed = new Uint8Array(4 + headerBytes.length + memory.length + offset);
	let at = 0;

	new DataView(packed.buffer).setUint32(0, headerBytes.length, true);
	at += 4;
	packed.set(headerBytes, at);
	at += headerBytes.length;
	packed.set(memory, at);
	at += memory.length;

	for (const chunk of chunks) {
		packed.set(chunk, at);
		at += chunk.length;
	}

	return packed;
}

function parentOf(path: string): string {
	const cut = path.lastIndexOf('/');

	return cut < 0 ? '' : path.slice(0, cut);
}

function nameOf(path: string): string {
	return path.slice(path.lastIndexOf('/') + 1);
}

function depthOf(path: string): number {
	return path.split('/').length;
}

function rebuildFiles(
	nodes: NodeRecord[],
	data: Uint8Array,
): { root: Directory; built: Map<string, Directory | File> } {
	const built = new Map<string, Directory | File>();
	const contents = new Map<string, Map<string, Directory | File>>();
	const contentsOf = (path: string) => {
		const known = contents.get(path) ?? new Map<string, Directory | File>();

		contents.set(path, known);

		return known;
	};
	const place = (node: NodeRecord, entry: Directory | File) => {
		entry.ino = BigInt(node.ino);
		built.set(node.path, entry);
		contentsOf(parentOf(node.path)).set(nameOf(node.path), entry);
	};

	for (const node of nodes.filter(({ directory }) => !directory)) {
		place(node, new File(data.slice(node.offset, node.offset + node.length)));
	}

	const folders = nodes
		.filter(({ directory }) => directory)
		.sort((left, right) => depthOf(right.path) - depthOf(left.path));

	for (const node of folders) {
		place(node, new Directory(contentsOf(node.path)));
	}

	return { root: new Directory(contentsOf('')), built };
}

/**
 * Unpacks a snapshot written by packSnapshot.
 * @param packed The packed snapshot.
 * @returns The memory, file system and descriptor table to resume from.
 */
export function unpackSnapshot(packed: Uint8Array): PhoneSnapshot {
	const headerLength = new DataView(packed.buffer, packed.byteOffset).getUint32(0, true);
	const header = JSON.parse(decoder.decode(packed.subarray(4, 4 + headerLength))) as Header;
	const memoryStart = 4 + headerLength;
	const memory = packed.subarray(memoryStart, memoryStart + header.memoryLength);
	const { root: files, built } = rebuildFiles(
		header.nodes,
		packed.subarray(memoryStart + header.memoryLength),
	);

	(Inode as unknown as InodeCounter).next_ino = BigInt(header.nextIno);

	return {
		memory,
		files,
		screens: header.screens,
		booted: header.booted,
		fds: (preopen) => [
			...Array.from({ length: RESERVED_FDS }, () => undefined),
			...header.fds.map((record) => {
				if (!record) {
					return undefined;
				}

				const entry = record.path === '' ? preopen.dir : built.get(record.path);

				if (record.directory) {
					return entry instanceof Directory ? new OpenDirectory(entry) : undefined;
				}

				if (!(entry instanceof File)) {
					return undefined;
				}

				const opened = new OpenFile(entry);

				opened.file_pos = BigInt(record.position);

				return opened;
			}),
		],
	};
}

async function folder(): Promise<FileSystemDirectoryHandle | undefined> {
	try {
		return await (
			await navigator.storage.getDirectory()
		).getDirectoryHandle(FOLDER, {
			create: true,
		});
	} catch {
		return undefined;
	}
}

/**
 * Names a snapshot by everything that decides what the boot produces.
 * @param parts The engine's identity and the boot's inputs.
 * @returns A hex digest.
 */
export async function snapshotKey(parts: (string | Uint8Array)[]): Promise<string> {
	const encoded = parts.map((part) => (typeof part === 'string' ? encoder.encode(part) : part));
	const joined = new Uint8Array(encoded.reduce((total, part) => total + 4 + part.length, 0));
	let at = 0;

	for (const part of encoded) {
		new DataView(joined.buffer).setUint32(at, part.length, true);
		joined.set(part, at + 4);
		at += 4 + part.length;
	}

	const digest = await crypto.subtle.digest('SHA-256', joined);

	return [...new Uint8Array(digest)].map((byte) => byte.toString(16).padStart(2, '0')).join('');
}

/**
 * Reads the snapshot saved under a key.
 * @param key The snapshot's key.
 * @returns Its bytes, or undefined when there is none.
 */
export async function readSnapshot(key: string): Promise<Uint8Array | undefined> {
	try {
		const handle = await (await folder())?.getFileHandle(`${key}.bin`);

		return handle ? new Uint8Array(await (await handle.getFile()).arrayBuffer()) : undefined;
	} catch {
		return undefined;
	}
}

async function dropOldest(directory: FileSystemDirectoryHandle, keeping: string) {
	const others: { name: string; changed: number }[] = [];

	for await (const [name, handle] of directory.entries()) {
		if (name !== keeping && handle instanceof FileSystemFileHandle) {
			others.push({ name, changed: (await handle.getFile()).lastModified });
		}
	}

	others.sort((left, right) => right.changed - left.changed);

	for (const { name } of others.slice(KEPT_SNAPSHOTS - 1)) {
		await directory.removeEntry(name);
	}
}

/**
 * Saves a snapshot under its key, keeping only the few newest.
 * @param key The snapshot's key.
 * @param packed Its bytes.
 * @returns Whether it was saved.
 */
export async function writeSnapshot(
	key: string,
	packed: Uint8Array<ArrayBuffer>,
): Promise<boolean> {
	const directory = await folder();

	if (!directory) {
		return false;
	}

	try {
		await dropOldest(directory, `${key}.bin`);

		const writable = await (
			await directory.getFileHandle(`${key}.bin`, { create: true })
		).createWritable();

		await writable.write(packed);
		await writable.close();

		return true;
	} catch (error) {
		console.warn(`Failed to save the phone snapshot ${key}:`, error);

		return false;
	}
}
