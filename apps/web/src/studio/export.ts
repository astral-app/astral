import { stringifyToml } from './engine/tools';
import type { Author } from '~/addons/types';

import { creditedAuthors, manifestEntries, type PluginDetails } from './workspace/plugin-details';

const CRC_TABLE = Array.from({ length: 256 }, (_, index) => {
	let value = index;

	for (let bit = 0; bit < 8; bit += 1)
		value = value & 1 ? 0xedb88320 ^ (value >>> 1) : value >>> 1;

	return value >>> 0;
});

function crc32(bytes: Uint8Array): number {
	let crc = 0xffffffff;

	for (const byte of bytes) crc = CRC_TABLE[(crc ^ byte) & 0xff] ^ (crc >>> 8);

	return (crc ^ 0xffffffff) >>> 0;
}

function header(size: number, fields: [number, number, number][]): Uint8Array<ArrayBuffer> {
	const view = new DataView(new ArrayBuffer(size));

	for (const [offset, width, value] of fields) {
		if (width === 4) {
			view.setUint32(offset, value, true);
		} else {
			view.setUint16(offset, value, true);
		}
	}

	return new Uint8Array(view.buffer);
}

export type ZipFile = { name: string; text?: string; bytes?: Uint8Array<ArrayBuffer> };
export type ManifestOptions = {
	name: string;
	api: string;
	permissions: string[];
	id?: string;
	description?: string;
	details?: PluginDetails;
	authors?: Author[];
	/** Whoever is signed in, credited beside the authors. */
	author?: Author;
};

export type Manifest = { id: string; text: string };

/**
 * Packs files into an uncompressed zip.
 * @param files The files.
 * @returns The zip.
 */
export function zip(files: ZipFile[]): Blob {
	const encoder = new TextEncoder();
	const parts: Uint8Array<ArrayBuffer>[] = [];
	const central: Uint8Array<ArrayBuffer>[] = [];
	let offset = 0;

	for (const file of files) {
		const name = encoder.encode(file.name);
		const data = file.bytes ?? encoder.encode(file.text ?? '');
		const crc = crc32(data);
		const local = header(30, [
			[0, 4, 0x04034b50],
			[4, 2, 20],
			[6, 2, 0x0800],
			[14, 4, crc],
			[18, 4, data.length],
			[22, 4, data.length],
			[26, 2, name.length],
		]);

		parts.push(local, name, data);
		central.push(
			header(46, [
				[0, 4, 0x02014b50],
				[4, 2, 20],
				[6, 2, 20],
				[8, 2, 0x0800],
				[16, 4, crc],
				[20, 4, data.length],
				[24, 4, data.length],
				[28, 2, name.length],
				[42, 4, offset],
			]),
			name,
		);
		offset += local.length + name.length + data.length;
	}

	const size = central.reduce((total, part) => total + part.length, 0);
	const end = header(22, [
		[0, 4, 0x06054b50],
		[8, 2, files.length],
		[10, 2, files.length],
		[12, 4, size],
		[16, 4, offset],
	]);

	return new Blob([...parts, ...central, end], { type: 'application/zip' });
}

/**
 * A lowercase, dash-separated ID part.
 * @param name The name.
 * @param fallback Used when the name has no letters or digits.
 * @returns The slug.
 */
export function slug(name: string | undefined, fallback = 'my-plugin'): string {
	return (
		String(name ?? '')
			.toLowerCase()
			.replace(/[^a-z0-9]+/g, '-')
			.replace(/^-|-$/g, '') || fallback
	);
}

/**
 * The ID a plugin runs under on a phone it's tried on, apart from one the marketplace installed.
 * @param name The plugin's name.
 * @returns The ID.
 */
export function deviceId(name: string): string {
	return `studio.${slug(name)}`;
}

/**
 * A plugin's manifest.toml.
 * @param options The plugin's name, authors, details, what its code needs and, when publishing, its ID.
 * @returns The plugin ID and the manifest text.
 */
export function manifest({
	name,
	api,
	permissions,
	details = {},
	id = typeof details.id === 'string' ? details.id : deviceId(name),
	description,
	authors,
	author,
}: ManifestOptions): Manifest {
	const text = stringifyToml({
		...manifestEntries(
			{ ...details, ...(description === undefined ? {} : { description }) },
			{ min_api_version: api, permissions },
		),
		id,
		name,
		authors: creditedAuthors(authors, author),
	});

	return { id, text };
}

/**
 * Saves a blob as a file.
 * @param blob The contents.
 * @param filename The file name.
 */
export function download(blob: Blob, filename: string) {
	const link = document.createElement('a');

	link.href = URL.createObjectURL(blob);
	link.download = filename;
	link.click();
	setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}
