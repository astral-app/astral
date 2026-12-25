import { STORE_LOCK, wholeText } from './opfs-names';
import type { WriteRequest } from './opfs-writer';
import { changedText, type StoredChange } from './stored-change';
import { TAB, tellTabs } from './tabs';

let writer: Worker | undefined;

function opfsAvailable(): boolean {
	return (
		typeof navigator !== 'undefined' && typeof navigator.storage?.getDirectory === 'function'
	);
}

function writerWorker(): Worker {
	writer ??= new Worker(new URL('./opfs-writer.ts', import.meta.url), { type: 'module' });

	return writer;
}

function fileName(key: string): string {
	return `${key}.json`;
}

async function readOpfs(key: string): Promise<string | undefined> {
	return navigator.locks.request(STORE_LOCK, async () =>
		wholeText(await navigator.storage.getDirectory(), fileName(key)),
	);
}

function readLocal(key: string): string | undefined {
	try {
		return localStorage.getItem(key) ?? undefined;
	} catch {
		return undefined;
	}
}

/**
 * Reads a studio file from the origin private file system, or from localStorage where an older visit left it.
 * @param key The storage key.
 * @returns The text, or undefined when nothing is saved.
 */
export async function readStored(key: string): Promise<string | undefined> {
	const saved = opfsAvailable() ? await readOpfs(key) : undefined;

	return saved ?? readLocal(key);
}

function changeLocal(key: string, change: StoredChange) {
	try {
		const text = changedText(readLocal(key), change);

		if (text === undefined) {
			localStorage.removeItem(key);
		} else {
			localStorage.setItem(key, text);
		}

		tellTabs({ from: TAB, key, change });
	} catch {
		return;
	}
}

/**
 * Changes a studio file in the origin private file system from a worker, or in localStorage without one, and
 * tells the other tabs once it is saved.
 * @param key The storage key.
 * @param change The change, which keeps what other tabs saved in the meantime.
 */
export function changeStored(key: string, change: StoredChange) {
	if (!opfsAvailable() || typeof Worker === 'undefined') {
		changeLocal(key, change);

		return;
	}

	const request: WriteRequest = { from: TAB, key, name: fileName(key), change };

	writerWorker().postMessage(
		change.kind === 'erase' ? request : { ...request, older: readLocal(key) },
	);

	if (change.kind === 'erase') {
		forgetLocal(key);
	}
}

function forgetLocal(key: string) {
	try {
		localStorage.removeItem(key);
	} catch {
		return;
	}
}
