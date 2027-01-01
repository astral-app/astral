import { createSignal, flush } from 'solid-js';

import type { AddonFile } from './addon-files';
import { readArchive, type ImportedAddon } from './archive';
import type { OpenAddon } from './projects';

const MOST_FILES = 2000;
const MOST_BYTES = 32 << 20;
const SKIPPED = /^(\.|node_modules$|target$)/;
const SETTLE_MS = 80;
const LOOK_AGAIN_MS = 1000;

/** What the folder link needs of the workspace. */
export type FolderHost = {
	/** Identifies what the studio's editor holds now. */
	readonly signature: string;
	/** The open addon. */
	openAddon: () => string | undefined;
	/** Adds the folder's addon, or finds the one it was before, and opens it. */
	openFromFolder: (content: ImportedAddon) => Promise<OpenAddon | undefined>;
	/** Replaces the open addon with what the folder holds, keeping the last state as a version. */
	takeFromFolder: (content: ImportedAddon) => Promise<void>;
	/** Asks whether the folder wins over edits made in the studio. */
	askWhichWins: (folder: string) => Promise<boolean>;
	tell: (title: string, message: string) => void;
};

type Watching = { stop: () => void };
type FolderObserver = {
	observe: (handle: FileSystemDirectoryHandle, options: { recursive: boolean }) => Promise<void>;
	disconnect: () => void;
};
type WithObserver = typeof globalThis & {
	FileSystemObserver?: new (changed: () => void) => FolderObserver;
};
type WithPicker = typeof globalThis & {
	showDirectoryPicker?: (options: {
		id: string;
		mode: 'read';
	}) => Promise<FileSystemDirectoryHandle>;
};

/** @returns True when this browser can read a folder on the computer. */
export function canOpenFolders(): boolean {
	return typeof (globalThis as WithPicker).showDirectoryPicker === 'function';
}

/**
 * Asks for a folder on this computer.
 * @returns The folder, or nothing when none was picked.
 */
export async function pickFolder(): Promise<FileSystemDirectoryHandle | undefined> {
	try {
		return await (globalThis as WithPicker).showDirectoryPicker?.({
			id: 'astral-addon',
			mode: 'read',
		});
	} catch (failure) {
		if (failure instanceof DOMException && failure.name === 'AbortError') {
			return undefined;
		}

		throw failure;
	}
}

/**
 * Reads every file of a folder, without hidden ones and what tools build.
 * @param folder The folder.
 * @returns The files by their path, in order.
 */
export async function readFolder(folder: FileSystemDirectoryHandle): Promise<AddonFile[]> {
	const files: AddonFile[] = [];
	let size = 0;

	async function read(directory: FileSystemDirectoryHandle, prefix: string): Promise<void> {
		for await (const entry of directory.values()) {
			if (SKIPPED.test(entry.name)) {
				continue;
			}

			if (entry.kind === 'directory') {
				await read(entry as FileSystemDirectoryHandle, `${prefix}${entry.name}/`);
				continue;
			}

			const file = await (entry as FileSystemFileHandle).getFile();

			size += file.size;

			if (files.length >= MOST_FILES || size > MOST_BYTES) {
				throw new Error("This folder is too big. Choose the addon's own folder.");
			}

			files.push({
				name: `${prefix}${file.name}`,
				bytes: new Uint8Array(await file.arrayBuffer()),
			});
		}
	}

	await read(folder, '');

	return files.sort((first, second) => (first.name < second.name ? -1 : 1));
}

/**
 * Finds the one addon a folder holds.
 * @param files The folder's files.
 * @param name The folder's name.
 * @returns The addon.
 */
export function addonInFolder(files: AddonFile[], name: string): ImportedAddon {
	const { addons } = readArchive(files, name);

	if (addons.length === 0) {
		throw new Error('This folder holds no addon: no main.lua, manifest.toml or theme.');
	}

	if (addons.length > 1) {
		throw new Error(`This folder holds ${addons.length} addons. Choose the folder of one.`);
	}

	if (addons[0].kind === 'bundle') {
		throw new Error(
			"A bundle's parts are addons of their own here. Choose the folder of one part.",
		);
	}

	return addons[0];
}

function sameFiles(first: AddonFile[], second: AddonFile[]): boolean {
	return (
		first.length === second.length &&
		first.every(
			({ name, bytes }, index) =>
				name === second[index].name &&
				bytes.length === second[index].bytes.length &&
				bytes.every((byte, at) => byte === second[index].bytes[at]),
		)
	);
}

async function observe(
	folder: FileSystemDirectoryHandle,
	changed: () => void,
): Promise<Watching | undefined> {
	const Observer = (globalThis as WithObserver).FileSystemObserver;

	if (!Observer) {
		return undefined;
	}

	let waiting: ReturnType<typeof setTimeout> | undefined;
	const observer = new Observer(() => {
		clearTimeout(waiting);
		waiting = setTimeout(changed, SETTLE_MS);
	});

	await observer.observe(folder, { recursive: true });

	return {
		stop: () => {
			clearTimeout(waiting);
			observer.disconnect();
		},
	};
}

/** Calls back after a folder's files changed: told by the browser, or by looking every second where it can't tell. */
async function watch(folder: FileSystemDirectoryHandle, changed: () => void): Promise<Watching> {
	const observed = await observe(folder, changed).catch(() => undefined);

	if (observed) {
		return observed;
	}

	const timer = setInterval(changed, LOOK_AGAIN_MS);

	return { stop: () => clearInterval(timer) };
}

function messageOf(failure: unknown): string {
	return failure instanceof Error ? failure.message : String(failure);
}

/** Keeps the open addon the same as a folder on this computer, so any editor can write it. */
export class OwnFolder {
	private readonly nameSignal = createSignal<string | undefined>(undefined);
	private folder?: FileSystemDirectoryHandle;
	private addon?: string;
	private files: AddonFile[] = [];
	private taken = '';
	private problem = '';
	private watching?: Watching;
	private looking?: Promise<void>;
	private changedMeanwhile = false;

	constructor(private readonly host: FolderHost) {}

	/** @returns The name of the folder the studio follows. */
	get name(): string | undefined {
		return this.nameSignal[0]();
	}

	/** @returns The addon that follows the folder. */
	get following(): string | undefined {
		return this.name === undefined ? undefined : this.addon;
	}

	/**
	 * Opens a folder's addon and follows the folder from then on.
	 * @param folder The folder.
	 */
	async open(folder: FileSystemDirectoryHandle) {
		this.stop();

		const files = await readFolder(folder);
		const opened = await this.host.openFromFolder(addonInFolder(files, folder.name));

		if (!opened) {
			return;
		}

		this.folder = folder;
		this.addon = opened.addon;
		this.files = files;
		this.taken = this.host.signature;
		this.nameSignal[1](folder.name);
		flush();
		this.watching = await watch(folder, () => void this.look());
	}

	/** Leaves the addon as it is and no longer follows the folder. */
	stop() {
		this.watching?.stop();
		this.watching = undefined;
		this.folder = undefined;
		this.problem = '';
		this.nameSignal[1](undefined);
		flush();
	}

	/**
	 * Takes over what changed in the folder, once its addon is the open one.
	 * @returns When the addon is as the folder is.
	 */
	look(): Promise<void> {
		this.changedMeanwhile = true;
		this.looking ??= this.takeUntilSettled().finally(() => (this.looking = undefined));

		return this.looking;
	}

	private async takeUntilSettled() {
		try {
			while (this.changedMeanwhile) {
				this.changedMeanwhile = false;
				await this.takeChanges();
			}

			this.problem = '';
		} catch (failure) {
			this.tellOnce(messageOf(failure));
		}
	}

	private async takeChanges() {
		const { folder } = this;

		if (!folder || this.host.openAddon() !== this.addon) {
			return;
		}

		const files = await readFolder(folder);

		if (folder !== this.folder || sameFiles(files, this.files)) {
			return;
		}

		const content = addonInFolder(files, folder.name);

		this.files = files;

		if (this.host.signature !== this.taken && !(await this.host.askWhichWins(folder.name))) {
			this.taken = this.host.signature;

			return;
		}

		if (folder !== this.folder || this.host.openAddon() !== this.addon) {
			this.files = [];

			return;
		}

		await this.host.takeFromFolder(content);
		this.taken = this.host.signature;
	}

	/** An editor that saves by renaming leaves a folder without its main file for a moment, so nothing stops here. */
	private tellOnce(problem: string) {
		if (problem === this.problem) {
			return;
		}

		this.problem = problem;
		this.host.tell(`Couldn't read ${this.folder?.name ?? 'the folder'}`, problem);
	}
}
