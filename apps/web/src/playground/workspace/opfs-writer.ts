type WriteRequest = { name: string; text?: string };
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

async function write({ name, text }: WriteRequest): Promise<void> {
	const directory = await navigator.storage.getDirectory();

	if (text === undefined) {
		await directory.removeEntry(name);

		return;
	}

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
	queue = queue.then(() => write(event.data)).catch(() => undefined);
});
