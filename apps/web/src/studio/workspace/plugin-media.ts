import type { AddonFile } from './addon-files';
import { toBase64 } from './base64';
import { nameProblem } from './plugin-files';

const TYPES: Record<string, string> = {
	png: 'image/png',
	webp: 'image/webp',
	mp3: 'audio/mpeg',
	m4a: 'audio/mp4',
	aac: 'audio/aac',
	wav: 'audio/wav',
	caf: 'audio/x-caf',
};
const KILOBYTE = 1024;
const LARGEST_FILE = 384 * KILOBYTE;
const LARGEST_TOTAL = 2 * KILOBYTE * KILOBYTE;
const numbers = new WeakMap<Uint8Array, number>();
let counted = 0;

/** What a file picker offers for a plugin's pictures and sounds. */
export const MEDIA_ACCEPT = Object.keys(TYPES)
	.map((extension) => `.${extension}`)
	.join();

function extensionOf(path: string): string {
	return path.slice(path.lastIndexOf('.') + 1).toLowerCase();
}

/**
 * What a picture or sound is.
 * @param path Its path in the plugin's folder.
 * @returns Its MIME type, or nothing for any other file.
 */
export function mediaType(path: string): string | undefined {
	return path.includes('.') && Object.hasOwn(TYPES, extensionOf(path))
		? TYPES[extensionOf(path)]
		: undefined;
}

/**
 * Whether a path names a picture.
 * @param path The path in the plugin's folder.
 * @returns True for a picture, false for a sound or anything else.
 */
export function isPicture(path: string): boolean {
	return mediaType(path)?.startsWith('image/') ?? false;
}

/**
 * How many bytes some files have together.
 * @param media The files.
 * @returns The sum.
 */
export function mediaSize(media: AddonFile[]): number {
	return media.reduce((total, { bytes }) => total + bytes.length, 0);
}

/**
 * Says why a plugin can't hold these pictures and sounds.
 * @param media All of the plugin's pictures and sounds.
 * @returns The reason, or nothing when it can.
 */
export function mediaProblem(media: AddonFile[]): string | undefined {
	for (const { name, bytes } of media) {
		const problem = nameProblem(name);

		if (problem) {
			return `${name}: ${problem}`;
		}

		if (!mediaType(name)) {
			return `${name} is not a PNG, WebP, MP3, M4A, AAC, WAV or CAF file.`;
		}

		if (bytes.length > LARGEST_FILE) {
			return `${name} is larger than ${LARGEST_FILE / KILOBYTE} kB, the most a phone takes.`;
		}
	}

	return mediaSize(media) > LARGEST_TOTAL
		? `Pictures and sounds can have ${LARGEST_TOTAL / KILOBYTE / KILOBYTE} MB together.`
		: undefined;
}

/**
 * Keeps the pictures and sounds a plugin can have, from anything read from outside.
 * @param files What was read.
 * @returns Those files, by name.
 */
export function pluginMedia(files: AddonFile[]): AddonFile[] {
	const kept: AddonFile[] = [];

	for (const file of files.toSorted((first, second) => (first.name < second.name ? -1 : 1))) {
		if (!mediaProblem([...kept, file])) {
			kept.push(file);
		}
	}

	return kept;
}

/**
 * Names the files as they are now.
 * @param media The files.
 * @returns A text that changes with every file added, replaced, renamed or removed.
 */
export function mediaKey(media: AddonFile[]): string {
	return media
		.map(({ name, bytes }) => {
			const number = numbers.get(bytes) ?? (counted += 1);

			numbers.set(bytes, number);

			return `${name}#${number}`;
		})
		.join();
}

/**
 * The files as a phone takes them with a push.
 * @param media The files.
 * @returns The bytes in base64, by path.
 */
export function pushedMedia(media: AddonFile[]): Record<string, string> {
	return Object.fromEntries(media.map(({ name, bytes }) => [name, toBase64(bytes)]));
}
