import { sha256Hex } from '~/studio/publish/signing-key';

import type { AddonFile } from './addon-files';

export type StoredFile = { hash: string; bytes: Uint8Array<ArrayBuffer> };

type Entry = [name: string, size: number];

const GROUPS = 32;
const ALONE = 1 << 20;
const FULL = 8 << 20;
const LENGTH_BYTES = 4;
const HASH_SEED = 5381;

function groupOf(name: string): number {
	let hash = HASH_SEED;

	for (let index = 0; index < name.length; index += 1) {
		hash = (Math.imul(hash, 33) + name.charCodeAt(index)) >>> 0;
	}

	return hash % GROUPS;
}

function byName(first: AddonFile, second: AddonFile): number {
	return first.name < second.name ? -1 : 1;
}

function sizeOf(files: AddonFile[]): number {
	return files.reduce((total, { bytes }) => total + bytes.length, 0);
}

function grouped(files: AddonFile[]): AddonFile[][] {
	const alone = files.filter(({ bytes }) => bytes.length >= ALONE).map((file) => [file]);
	const groups = new Map<number, AddonFile[][]>();

	for (const file of files) {
		if (file.bytes.length >= ALONE) {
			continue;
		}

		const parts = groups.get(groupOf(file.name)) ?? [[]];
		const last = parts[parts.length - 1];

		if (sizeOf(last) + file.bytes.length > FULL) {
			parts.push([file]);
		} else {
			last.push(file);
		}

		groups.set(groupOf(file.name), parts);
	}

	return [...alone, ...[...groups.values()].flat()];
}

function joined(files: AddonFile[]): Uint8Array<ArrayBuffer> {
	const entries: Entry[] = files.map(({ name, bytes }) => [name, bytes.length]);
	const head = new TextEncoder().encode(JSON.stringify(entries));
	const whole = new Uint8Array(LENGTH_BYTES + head.length + sizeOf(files));
	let at = LENGTH_BYTES + head.length;

	new DataView(whole.buffer).setUint32(0, head.length, true);
	whole.set(head, LENGTH_BYTES);

	for (const { bytes } of files) {
		whole.set(bytes, at);
		at += bytes.length;
	}

	return whole;
}

/**
 * Puts a pack's files into a few larger ones, so a pack of thousands of pictures takes few requests and a
 * changed picture sends only the one it is in. The same files always make the same ones.
 * @param files The pack's files.
 * @returns The larger files with the SHA-256 that names them, in the order of their names.
 */
export async function packedFiles(files: AddonFile[]): Promise<StoredFile[]> {
	const packed = await Promise.all(
		grouped([...files].sort(byName)).map(async (group) => {
			const bytes = joined(group);

			return { hash: await sha256Hex(bytes), bytes };
		}),
	);

	return packed.sort((first, second) => (first.hash < second.hash ? -1 : 1));
}

function isEntry(value: unknown): value is Entry {
	return Array.isArray(value) && typeof value[0] === 'string' && Number.isInteger(value[1]);
}

/**
 * Takes a larger file apart again.
 * @param whole What `packedFiles` made.
 * @returns The pack's files in it.
 */
export function unpackedFiles(whole: Uint8Array<ArrayBuffer>): AddonFile[] {
	const length = new DataView(whole.buffer, whole.byteOffset).getUint32(0, true);
	const head = whole.subarray(LENGTH_BYTES, LENGTH_BYTES + length);
	const entries: unknown = JSON.parse(new TextDecoder().decode(head));

	if (!Array.isArray(entries) || !entries.every(isEntry)) {
		throw new Error("A stored file isn't one of the studio's.");
	}

	let at = LENGTH_BYTES + length;

	return entries.map(([name, size]) => {
		const bytes = whole.slice(at, at + size);

		at += size;

		return { name, bytes };
	});
}
