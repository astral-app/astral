import { STORE_LOCK, isWhole, spareName } from './opfs-names';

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

async function readFile(name: string): Promise<string | undefined> {
	try {
		const directory = await navigator.storage.getDirectory();
		const file = await directory.getFileHandle(name);

		return await (await file.getFile()).text();
	} catch {
		return undefined;
	}
}

async function readOpfs(key: string): Promise<string | undefined> {
	return navigator.locks.request(STORE_LOCK, async () => {
		const name = fileName(key);
		const saved = await readFile(name);

		return isWhole(saved) ? saved : ((await readFile(spareName(name))) ?? saved);
	});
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

/**
 * Saves a studio file to the origin private file system from a worker, or to localStorage without one.
 * @param key The storage key.
 * @param text The text to save.
 */
export function writeStored(key: string, text: string): void {
	if (opfsAvailable() && typeof Worker !== 'undefined') {
		writerWorker().postMessage({ name: fileName(key), text });
		return;
	}

	try {
		localStorage.setItem(key, text);
	} catch {
		return;
	}
}

/**
 * Deletes a studio file wherever it was saved.
 * @param key The storage key.
 */
export function eraseStored(key: string): void {
	if (opfsAvailable() && typeof Worker !== 'undefined') {
		writerWorker().postMessage({ name: fileName(key) });
	}

	try {
		localStorage.removeItem(key);
	} catch {
		return;
	}
}
