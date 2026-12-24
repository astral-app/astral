import { STORE_LOCK, spareName, wholeText } from './opfs-names';
import { changedText } from './stored-change';
import { tellTabs, type TabNews } from './tabs';

/** A change to a saved file, with what an older studio left in localStorage in case the file isn't there yet. */
export type WriteRequest = Required<TabNews> & { name: string; older?: string };
type SyncAccessHandle = {
	truncate(size: number): void;
	write(bytes: Uint8Array, options: { at: number }): number;
	flush(): void;
	close(): void;
};
type SyncFileHandle = FileSystemFileHandle & {
	createSyncAccessHandle(): Promise<SyncAccessHandle>;
};

function hasSyncAccess(file: FileSystemFileHandle): file is SyncFileHandle {
	return 'createSyncAccessHandle' in file;
}

const encoder = new TextEncoder();
let queue = Promise.resolve();

async function remove(directory: FileSystemDirectoryHandle, name: string): Promise<void> {
	await directory.removeEntry(name).catch(() => undefined);
}

async function write({ name, change, older }: WriteRequest): Promise<void> {
	const directory = await navigator.storage.getDirectory();
	const spare = spareName(name);
	const text = changedText((await wholeText(directory, name)) ?? older, change);

	if (text === undefined) {
		await remove(directory, name);
		await remove(directory, spare);

		return;
	}

	await fill(directory, spare, text);
	await fill(directory, name, text);
	await remove(directory, spare);
}

async function save({ name, older, ...news }: WriteRequest): Promise<void> {
	await navigator.locks.request(STORE_LOCK, () => write({ name, older, ...news }));
	tellTabs(news);
}

async function fill(
	directory: FileSystemDirectoryHandle,
	name: string,
	text: string,
): Promise<void> {
	const file = await directory.getFileHandle(name, { create: true });

	if (!hasSyncAccess(file)) {
		return;
	}

	const handle = await file.createSyncAccessHandle();

	try {
		const bytes = encoder.encode(text);

		handle.truncate(0);
		handle.write(bytes, { at: 0 });
		handle.flush();
	} finally {
		handle.close();
	}
}

addEventListener('message', (event: MessageEvent<WriteRequest>) => {
	queue = queue.then(() => save(event.data)).catch(() => undefined);
});
