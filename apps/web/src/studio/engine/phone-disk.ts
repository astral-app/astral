const DATABASE = 'astral.studio.phones';
const STORE = 'disks';
const MAX_BYTES = 64 * 1024 * 1024;
const REBUILT =
	/^(?:plugins|internal|bytecode|discord|catalog)\/|^(?:launch-guard\.toml|dev-pairing-code|plugin-trace)$|-shm$/;

/** What a phone keeps between restarts: its files by path. */
export type PhoneDisk = Map<string, Uint8Array>;

/**
 * Says whether a file holds what people or addons saved, rather than what core writes again on each start.
 * @param path The file's path on the phone.
 * @returns True for files worth keeping.
 */
export function isKept(path: string): boolean {
	return !REBUILT.test(path);
}

/**
 * Compares two disks.
 * @param left One disk.
 * @param right The other.
 * @returns True when both hold the same files with the same bytes.
 */
export function sameDisk(left: PhoneDisk, right: PhoneDisk): boolean {
	return (
		left.size === right.size &&
		[...left].every(([path, bytes]) => {
			const other = right.get(path);

			return (
				other?.length === bytes.length &&
				bytes.every((byte, index) => byte === other[index])
			);
		})
	);
}

function finished<T>(request: IDBRequest<T>): Promise<T> {
	return new Promise((resolve, reject) => {
		request.addEventListener('success', () => resolve(request.result));
		request.addEventListener('error', () => reject(request.error ?? new Error('No storage.')));
	});
}

async function disks(mode: IDBTransactionMode): Promise<IDBObjectStore> {
	const opening = indexedDB.open(DATABASE, 1);

	opening.addEventListener('upgradeneeded', () => opening.result.createObjectStore(STORE));

	return (await finished(opening)).transaction(STORE, mode).objectStore(STORE);
}

/**
 * Reads what a phone kept.
 * @param key The phone's key.
 * @returns Its files, or none when it is new or the browser keeps nothing.
 */
export async function readDisk(key: string): Promise<PhoneDisk> {
	try {
		const store = await disks('readonly');

		return ((await finished(store.get(key))) as PhoneDisk | undefined) ?? new Map();
	} catch {
		return new Map();
	}
}

/**
 * Keeps a phone's files for its next start.
 * @param key The phone's key.
 * @param disk Its files.
 * @returns True when the browser took them.
 */
export async function writeDisk(key: string, disk: PhoneDisk): Promise<boolean> {
	const size = [...disk.values()].reduce((total, bytes) => total + bytes.length, 0);

	if (size > MAX_BYTES) {
		return false;
	}

	try {
		const store = await disks('readwrite');

		await finished(store.put(disk, key));

		return true;
	} catch {
		return false;
	}
}

/**
 * Forgets everything a phone kept.
 * @param key The phone's key.
 */
export async function eraseDisk(key: string) {
	const store = await disks('readwrite');

	await finished(store.delete(key));
}
