import { createSignal, flush } from 'solid-js';

import { partsListing, type BundleParts } from '~/studio/builders/bundle-parts';

import { readStored as readStoredText, writeStored } from './opfs-store';
import { listing, type PluginFiles } from './plugin-files';

const STORAGE_KEY = 'astral.playground.history';
const MAX_VERSIONS = 40;
const AUTOMATIC_GAP_MS = 5 * 60 * 1000;

export type Version = {
	at: number;
	source: string;
	modules?: PluginFiles;
	parts?: BundleParts;
};
export type VersionContent = Omit<Version, 'at'>;

type Stored = Record<string, Version[]>;

function parseStored(text: string | undefined): Stored {
	try {
		return text ? (JSON.parse(text) as Stored) : {};
	} catch {
		return {};
	}
}

/**
 * Writes a version as one text, to compare it with another.
 * @param content Its source, a plugin's other files and a bundle's parts.
 * @returns The text.
 */
export function versionText({ source, modules, parts }: VersionContent): string {
	return parts ? `${listing(source, modules)}\n${partsListing(parts)}` : listing(source, modules);
}

function sameVersion(first: VersionContent, second: VersionContent): boolean {
	return (
		versionText(first) === versionText(second) &&
		JSON.stringify(first.parts) === JSON.stringify(second.parts)
	);
}

/** Saved versions of each plugin, newest first, kept in the browser. */
export class History {
	private readonly storedSignal = createSignal<Stored>({});

	/** Reads the versions this browser saved. */
	async load() {
		const stored = parseStored(await readStoredText(STORAGE_KEY));

		this.storedSignal[1](() => stored);
		flush();
	}

	private get stored(): Stored {
		return this.storedSignal[0]();
	}

	private write(next: Stored) {
		this.storedSignal[1](() => next);
		flush();

		writeStored(STORAGE_KEY, JSON.stringify(next));
	}

	/**
	 * The versions of one plugin.
	 * @param plugin The plugin's id.
	 * @returns Newest first.
	 */
	versions(plugin: string): Version[] {
		return this.stored[plugin] ?? [];
	}

	/**
	 * Keeps the source as a version when it changed and the last one is old enough, or always when forced.
	 * @param plugin The plugin's id.
	 * @param content Its source, other files and parts now.
	 * @param force Record even when the last version is recent.
	 */
	record(plugin: string, { source, modules, parts }: VersionContent, force = false) {
		const versions = this.versions(plugin);
		const latest = versions[0];

		if (latest && sameVersion(latest, { source, modules, parts })) {
			return;
		}

		if (!force && latest && Date.now() - latest.at < AUTOMATIC_GAP_MS) {
			return;
		}

		this.write({
			...this.stored,
			[plugin]: [
				{ at: Date.now(), source, modules, ...(parts ? { parts } : {}) },
				...versions,
			].slice(0, MAX_VERSIONS),
		});
	}

	/**
	 * Drops a deleted plugin's versions.
	 * @param plugin The plugin's id.
	 */
	forget(plugin: string) {
		const { [plugin]: _dropped, ...rest } = this.stored;

		this.write(rest);
	}
}
