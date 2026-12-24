import type { AddonFile } from './addon-files';
import { eraseStored, readStored, writeStored } from './opfs-store';

const PREFIX = 'astral.playground.files.';
const written = new Map<string, AddonFile[]>();

export function toBase64(bytes: Uint8Array): string {
	let binary = '';

	for (const byte of bytes) {
		binary += String.fromCharCode(byte);
	}

	return btoa(binary);
}

export function fromBase64(text: string): Uint8Array<ArrayBuffer> {
	return Uint8Array.from(atob(text), (character) => character.charCodeAt(0));
}

/**
 * Reads the images or fonts this browser keeps for a pack.
 * @param addon The addon's id.
 * @returns The files by their path in the pack, none when the pack was made in another browser.
 */
export async function readPackFiles(addon: string): Promise<AddonFile[]> {
	const fresh = written.get(addon);

	if (fresh) {
		return [...fresh];
	}

	const text = await readStored(`${PREFIX}${addon}`);

	try {
		const stored = JSON.parse(text ?? '{}') as Record<string, string>;

		return Object.entries(stored).map(([name, bytes]) => ({ name, bytes: fromBase64(bytes) }));
	} catch {
		return [];
	}
}

/**
 * Keeps a pack's images or fonts in this browser.
 * @param addon The addon's id.
 * @param files The files by their path in the pack.
 */
export function writePackFiles(addon: string, files: AddonFile[]) {
	written.set(addon, [...files]);
	writeStored(
		`${PREFIX}${addon}`,
		JSON.stringify(Object.fromEntries(files.map((file) => [file.name, toBase64(file.bytes)]))),
	);
}

/**
 * Drops a deleted pack's images or fonts.
 * @param addon The addon's id.
 */
export function erasePackFiles(addon: string) {
	written.delete(addon);
	eraseStored(`${PREFIX}${addon}`);
}
