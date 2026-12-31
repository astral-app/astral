import { API } from '~/account/session';
import type { Missing } from '~/studio/engine/rust/service-studio-files.gen';
import type { Shared, SharedAddon } from '~/studio/engine/rust/service-studio-shares.gen';
import type { JsonObject } from '~/json';
import { sha256Hex } from '~/studio/publish/signing-key';

import type { AddonFile } from './addon-files';
import type { Cloud } from './cloud';
import { packedFiles, unpackedFiles, type StoredFile } from './packed-files';
import { readPackFiles, writePackFiles } from './pack-store';
import { kindOf, type Projects, type SavedAddon } from './projects';

export type FoundFiles = {
	files: AddonFile[];
	/** The stored files these are, when the account lists them. */
	stored?: string[];
	/** True when this browser doesn't keep them yet. */
	fetched?: boolean;
	/** True when this browser had files the account lacks. */
	added?: boolean;
};

const FILES = '/v1/studio/files';
const SHARES = '/v1/studio/shares';
const AT_ONCE = 4;
const ASKED_AT_ONCE = 1000;
const GONE = 404;

/** Whether an addon keeps files of its own: pictures, fonts or sounds. */
export function holdsFiles(
	addon: Pick<SavedAddon, 'kind'> & { files?: number | AddonFile[] },
): boolean {
	const kind = kindOf(addon);
	const count = typeof addon.files === 'number' ? addon.files : (addon.files?.length ?? 0);

	return kind.endsWith('-pack') || kind === 'shader' || (kind === 'plugin' && count > 0);
}

function isMissing(value: Partial<Missing> | undefined): value is Missing {
	return Array.isArray(value?.missing);
}

/** Runs a job for each item, a few at a time. */
async function each<T>(items: T[], run: (item: T) => Promise<void>) {
	const left = [...items];
	const workers = Array.from({ length: AT_ONCE }, async () => {
		for (let item = left.shift(); item !== undefined; item = left.shift()) {
			await run(item);
		}
	});

	await Promise.all(workers);
}

/**
 * Fetches stored files and takes them apart.
 * @param hashes The names of the stored files.
 * @param fetchFile How to ask for one.
 * @returns The pack's files, or nothing when a stored one is gone.
 */
async function fetchFiles(
	hashes: string[],
	fetchFile: (hash: string) => Promise<Response>,
): Promise<AddonFile[] | undefined> {
	const files: AddonFile[] = [];
	let gone = false;

	await each(hashes, async (hash) => {
		const response = gone ? undefined : await fetchFile(hash);

		if (!response || response.status === GONE) {
			gone = true;

			return;
		}

		const bytes = response.ok ? new Uint8Array(await response.arrayBuffer()) : undefined;

		if (!bytes || (await sha256Hex(bytes)) !== hash) {
			throw new Error("Couldn't get all files of a pack. Try again in a moment.");
		}

		files.push(...unpackedFiles(bytes));
	});

	return gone ? undefined : files;
}

/** The files of an account's packs, which follow it to other browsers. */
export class PackCloud {
	private account?: string;
	private available = true;
	private readonly here = new Map<string, string>();
	private readonly checked = new Set<string>();

	constructor(
		private readonly projects: Projects,
		private readonly cloud: Cloud,
	) {}

	/** Asks which files are missing; a service that doesn't know the question can't be read by a browser at all. */
	private async ask(files: string[]): Promise<Response | undefined> {
		try {
			return await this.cloud.send('POST', FILES, JSON.stringify({ files }));
		} catch (failure) {
			if (failure instanceof TypeError) {
				return undefined;
			}

			throw failure;
		}
	}

	/** The stored files the account lacks, or nothing when the service doesn't keep files yet. */
	private async missing(hashes: string[]): Promise<Set<string> | undefined> {
		const missing = new Set<string>();

		for (let start = 0; start < hashes.length; start += ASKED_AT_ONCE) {
			const files = hashes.slice(start, start + ASKED_AT_ONCE);
			const response = await this.ask(files);

			if (!response) {
				return undefined;
			}

			const answer = response.ok
				? ((await response.json().catch(() => undefined)) as Partial<Missing> | undefined)
				: undefined;

			if (response.status === GONE || (response.ok && !isMissing(answer))) {
				this.available = false;

				return undefined;
			}

			if (!isMissing(answer)) {
				throw new Error(`astral answered ${response.status}.`);
			}

			for (const hash of answer.missing) {
				missing.add(hash);
			}
		}

		return missing;
	}

	/** Stores what the account lacks of some files; false when the service doesn't keep files yet. */
	private async store(packed: StoredFile[]): Promise<boolean> {
		const missing = await this.missing(packed.map(({ hash }) => hash));

		if (!missing) {
			return false;
		}

		await each(
			packed.filter(({ hash }) => missing.has(hash)),
			async ({ hash, bytes }) => {
				const response = await this.cloud.send('PUT', `${FILES}/${hash}`, bytes);

				if (!response.ok) {
					const { message } = (await response.json().catch(() => ({}))) as {
						message?: string;
					};

					throw new Error(message ?? `astral answered ${response.status}.`);
				}
			},
		);

		return true;
	}

	/**
	 * Stores the files of every pack that changed here, and lists them in the pack for other browsers.
	 * @returns Why a pack's files couldn't be stored, if so.
	 */
	async upload(): Promise<string | undefined> {
		this.meetAccount();

		if (!this.available) {
			return undefined;
		}

		const packs = this.projects.projects.flatMap(({ addons }) => addons).filter(holdsFiles);
		const unsure = packs.filter(({ id, stored }) => stored && !this.checked.has(id));
		const lost = await this.missing(unsure.flatMap(({ stored }) => stored ?? []));

		if (!lost) {
			return undefined;
		}

		for (const pack of packs) {
			if (pack.stored && !pack.stored.some((hash) => lost.has(hash))) {
				this.checked.add(pack.id);
				continue;
			}

			try {
				await this.uploadPack(pack);
			} catch (failure) {
				const reason = failure instanceof Error ? failure.message : String(failure);

				return `The files of ${pack.name} stay in this browser. ${reason}`;
			}
		}

		return undefined;
	}

	private async uploadPack({ id, files: count = 0, stored, updated }: SavedAddon) {
		const files = await readPackFiles(id);

		if (files.length === 0 || files.length < count) {
			return;
		}

		const packed = await packedFiles(files);
		const hashes = packed.map(({ hash }) => hash);

		if (stored && stored.join() !== hashes.join()) {
			return;
		}

		if (await this.store(packed)) {
			this.here.set(id, hashes.join());
			this.checked.add(id);

			if (!stored) {
				this.projects.noteStored(id, hashes, updated);
			}
		}
	}

	/**
	 * A pack's files, fetched from the account when it holds newer ones than this browser.
	 * @param pack The saved pack.
	 * @returns The files, and what to change here once they are used.
	 */
	async find(pack: SavedAddon): Promise<FoundFiles> {
		const { id, stored, files: count = 0 } = pack;
		const here = await readPackFiles(id);

		this.meetAccount();

		if (!stored || !this.cloud.hasSession || this.here.get(id) === stored.join()) {
			return { files: here };
		}

		const hashes = here.length > 0 ? (await packedFiles(here)).map(({ hash }) => hash) : [];

		if (hashes.join() === stored.join()) {
			return { files: here, stored };
		}

		const there = await fetchFiles(stored, (hash) =>
			this.cloud.send('GET', `${FILES}/${hash}`),
		);

		if (!there) {
			return { files: here };
		}

		if (there.length >= count) {
			return { files: there, stored, fetched: true };
		}

		const names = new Set(here.map(({ name }) => name));
		const files = [...there.filter(({ name }) => !names.has(name)), ...here];

		return { files, stored, fetched: true, added: files.length >= count };
	}

	/**
	 * Keeps the files `find` got in this browser.
	 * @param id The pack's id.
	 * @param found What `find` answered.
	 */
	keep(id: string, { files, stored, fetched, added }: FoundFiles) {
		if (fetched) {
			writePackFiles(id, files);
		}

		if (added) {
			this.projects.forgetStored(id);
		} else if (stored) {
			this.here.set(id, stored.join());
		}
	}

	/**
	 * A pack's files, which this browser then keeps too.
	 * @param pack The saved pack.
	 * @returns The files.
	 */
	async filesOf(pack: SavedAddon): Promise<AddonFile[]> {
		const found = await this.find(pack);

		this.keep(pack.id, found);

		return found.files;
	}

	/** Starts over when someone else signed in. */
	private meetAccount() {
		if (this.account !== this.cloud.account?.id) {
			this.account = this.cloud.account?.id;
			this.available = true;
			this.checked.clear();
		}
	}

	/**
	 * Shares an addon with a link that lasts a while.
	 * @param document The addon, without its files.
	 * @param packed Its files.
	 * @returns Where it is and until when, or nothing when the service doesn't share packs yet.
	 */
	async share(document: JsonObject, packed: StoredFile[]): Promise<Shared | undefined> {
		if (!(await this.store(packed))) {
			return undefined;
		}

		const files = packed.map(({ hash }) => hash);
		const response = await this.cloud.send('POST', SHARES, JSON.stringify({ document, files }));
		const answer = (await response.json().catch(() => ({}))) as Partial<Shared> & {
			message?: string;
		};

		if (response.status === GONE) {
			return undefined;
		}

		if (!response.ok || !answer.id || !answer.expires_at) {
			throw new Error(answer.message ?? `astral answered ${response.status}.`);
		}

		return { id: answer.id, expires_at: answer.expires_at };
	}
}

/**
 * Fetches a shared addon, which needs no account.
 * @param id The share's ID.
 * @returns The addon without its files, or nothing when the link has ended.
 */
export async function fetchSharedAddon(id: string): Promise<JsonObject | undefined> {
	const response = await fetch(`${API}${SHARES}/${encodeURIComponent(id)}`);

	if (response.status === GONE) {
		return undefined;
	}

	if (!response.ok) {
		throw new Error(`astral answered ${response.status}.`);
	}

	return ((await response.json()) as SharedAddon).document;
}

/**
 * Fetches files of a shared addon.
 * @param id The share's ID.
 * @param stored The names of its stored files.
 * @returns The files, or nothing when the link has ended.
 */
export function fetchSharedFiles(id: string, stored: string[]): Promise<AddonFile[] | undefined> {
	return fetchFiles(stored, (hash) =>
		fetch(`${API}${SHARES}/${encodeURIComponent(id)}/files/${encodeURIComponent(hash)}`),
	);
}
