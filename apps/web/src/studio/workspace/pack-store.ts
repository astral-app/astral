import type { AddonFile } from './addon-files';
import { changeStored, readStored } from './opfs-store';
import type { TabNews } from './tabs';

const PREFIX = 'astral.playground.files.';
const CHUNK = 0x8000;
const written = new Map<string, AddonFile[]>();

export function toBase64(bytes: Uint8Array): string {
	let binary = '';

	for (let start = 0; start < bytes.length; start += CHUNK) {
		binary += String.fromCharCode(...bytes.subarray(start, start + CHUNK));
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
	changeStored(`${PREFIX}${addon}`, {
		kind: 'whole',
		text: JSON.stringify(
			Object.fromEntries(files.map((file) => [file.name, toBase64(file.bytes)])),
		),
	});
}

/**
 * Drops a deleted pack's images or fonts.
 * @param addon The addon's id.
 */
export function erasePackFiles(addon: string) {
	written.delete(addon);
	changeStored(`${PREFIX}${addon}`, { kind: 'erase' });
}

/**
 * Reads a pack's files again next time after another tab changed them.
 * @param news The other tab's change.
 */
export function hearPackFiles({ key }: TabNews) {
	if (key.startsWith(PREFIX)) {
		written.delete(key.slice(PREFIX.length));
	}
}
