import { zipEntries } from '~/studio/workspace/archive';

/** A file in a dropped folder or zip, read only when it's needed. */
export type DroppedFile = { path: string; read: () => Promise<Uint8Array<ArrayBuffer>> };

const ZIP = /\.zip$/i;
const READ_AT_ONCE = 100;

function fromFile(file: File, path = file.webkitRelativePath || file.name): DroppedFile {
	return { path, read: async () => new Uint8Array(await file.arrayBuffer()) };
}

async function fromZip(file: File): Promise<DroppedFile[]> {
	return zipEntries(await file.arrayBuffer()).map(({ name, read }) => ({ path: name, read }));
}

function childrenOf(folder: FileSystemDirectoryEntry): Promise<FileSystemEntry[]> {
	const reader = folder.createReader();
	const found: FileSystemEntry[] = [];

	return new Promise((resolve, reject) => {
		function next() {
			reader.readEntries((entries) => {
				found.push(...entries);

				if (entries.length === 0) {
					resolve(found);
				} else {
					next();
				}
			}, reject);
		}

		next();
	});
}

async function filesUnder(entry: FileSystemEntry): Promise<File[]> {
	if (entry.isFile) {
		return [
			await new Promise<File>((resolve, reject) => {
				(entry as FileSystemFileEntry).file(resolve, reject);
			}),
		];
	}

	const children = await childrenOf(entry as FileSystemDirectoryEntry);
	const files: File[] = [];

	for (let start = 0; start < children.length; start += READ_AT_ONCE) {
		const batch = children.slice(start, start + READ_AT_ONCE);

		files.push(...(await Promise.all(batch.map(filesUnder))).flat());
	}

	return files;
}

/**
 * Lists chosen files, with what's inside any zip instead of the zip.
 * @param files The files.
 * @returns Every file.
 */
export async function chosenFiles(files: File[]): Promise<DroppedFile[]> {
	const lists = await Promise.all(
		files.map((file) => (ZIP.test(file.name) ? fromZip(file) : [fromFile(file)])),
	);

	return lists.flat();
}

/**
 * Lists everything dropped, with what's inside folders and zips.
 * @param event The drop.
 * @returns Every file.
 */
export async function droppedFiles(event: DragEvent): Promise<DroppedFile[]> {
	const entries = [...(event.dataTransfer?.items ?? [])].flatMap(
		(item) => item.webkitGetAsEntry() ?? [],
	);

	if (!entries.some((entry) => entry.isDirectory)) {
		return chosenFiles([...(event.dataTransfer?.files ?? [])]);
	}

	return chosenFiles((await Promise.all(entries.map(filesUnder))).flat());
}
