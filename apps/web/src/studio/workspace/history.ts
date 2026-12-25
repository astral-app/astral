import { createSignal, flush } from 'solid-js';

import { partsListing, type BundleParts } from '~/studio/builders/bundle-parts';

import { changeStored, readStored as readStoredText } from './opfs-store';
import { listing, type PluginFiles } from './plugin-files';
import { askRules } from './project-rules';
import type { StoredVersions } from './stored-change';
import type { TabNews } from './tabs';

const STORAGE_KEY = 'astral.playground.history';
const AUTOMATIC_GAP_MS = 5 * 60 * 1000;

export type Version = {
	at: number;
	source: string;
	modules?: PluginFiles;
	parts?: BundleParts;
};
export type VersionContent = Omit<Version, 'at'>;

function parseStored(text: string | undefined): StoredVersions {
	try {
		return text ? (JSON.parse(text) as StoredVersions) : {};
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

function withoutVersions(stored: StoredVersions, addon: string): StoredVersions {
	const { [addon]: _dropped, ...rest } = stored;

	return rest;
}

/** Saved versions of each plugin, newest first, kept in the browser. */
export class History {
	private readonly storedSignal = createSignal<StoredVersions>({});

	/** Reads the versions this browser saved. */
	async load() {
		const stored = parseStored(await readStoredText(STORAGE_KEY));

		this.storedSignal[1](() => stored);
		flush();
	}

	private get stored(): StoredVersions {
		return this.storedSignal[0]();
	}

	private keep(addon: string, version: Version) {
		const versions = { [addon]: this.versions(addon) };

		this.show({
			...this.stored,
			...askRules('keep_version', { versions, addon, version }),
		});
	}

	private show(next: StoredVersions) {
		this.storedSignal[1](() => next);
		flush();
	}

	/**
	 * Follows what another tab did to the versions.
	 * @param news The other tab's change.
	 */
	hear({ key, change }: TabNews) {
		if (key !== STORAGE_KEY) {
			return;
		}

		if (change?.kind === 'version') {
			this.keep(change.addon, change.version);
		} else if (change?.kind === 'forget') {
			this.show(withoutVersions(this.stored, change.addon));
		}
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

		const version = { at: Date.now(), source, modules, ...(parts ? { parts } : {}) };

		this.keep(plugin, version);
		changeStored(STORAGE_KEY, { kind: 'version', addon: plugin, version });
	}

	/**
	 * Keeps a version that lost to a newer one from another tab or computer, unless it is saved already.
	 * @param plugin The plugin's id.
	 * @param content The version that lost.
	 * @param force Keep it even when the last version is recent.
	 */
	rescue(plugin: string, content: VersionContent, force: boolean) {
		if (!this.versions(plugin).some((version) => sameVersion(version, content))) {
			this.record(plugin, content, force);
		}
	}

	/**
	 * Drops a deleted plugin's versions.
	 * @param plugin The plugin's id.
	 */
	forget(plugin: string) {
		this.show(withoutVersions(this.stored, plugin));
		changeStored(STORAGE_KEY, { kind: 'forget', addon: plugin });
	}
}
