import type { Version } from './history';
import { mergeStates } from './merge';
import type { Stored as StoredProjects } from './projects';

export const MAX_VERSIONS = 40;

export type StoredVersions = Record<string, Version[]>;

/** One write to a studio file, which keeps what other tabs wrote to it since this one read it. */
export type StoredChange =
	| { kind: 'whole'; text: string }
	| { kind: 'erase' }
	| { kind: 'projects'; text: string }
	| { kind: 'version'; addon: string; version: Version }
	| { kind: 'forget'; addon: string };

function parsed<T>(text: string | undefined): T | undefined {
	try {
		return text ? (JSON.parse(text) as T) : undefined;
	} catch {
		return undefined;
	}
}

/**
 * Adds a version to an addon's saved ones, newest first.
 * @param stored Every addon's versions.
 * @param addon The addon's id.
 * @param version The version.
 * @returns The versions with it, without the oldest when there are too many.
 */
export function withVersion(
	stored: StoredVersions,
	addon: string,
	version: Version,
): StoredVersions {
	const versions = [version, ...(stored[addon] ?? [])]
		.toSorted((first, second) => second.at - first.at)
		.slice(0, MAX_VERSIONS);

	return { ...stored, [addon]: versions };
}

/**
 * Drops an addon's saved versions.
 * @param stored Every addon's versions.
 * @param addon The addon's id.
 * @returns The other addons' versions.
 */
export function withoutVersions(stored: StoredVersions, addon: string): StoredVersions {
	const { [addon]: _dropped, ...rest } = stored;

	return rest;
}

function mergedProjects(saved: string | undefined, text: string): string {
	const theirs = parsed<StoredProjects>(saved);
	const ours = parsed<StoredProjects>(text);

	if (!theirs || !ours) {
		return text;
	}

	return JSON.stringify({
		...ours,
		...mergeStates(
			{ collections: ours.collections, deleted: ours.deleted ?? {} },
			{ collections: theirs.collections, deleted: theirs.deleted ?? {} },
		),
	});
}

/**
 * Makes a change to a studio file.
 * @param saved What the file holds now.
 * @param change The change.
 * @returns What it holds after, or nothing when it goes.
 */
export function changedText(saved: string | undefined, change: StoredChange): string | undefined {
	if (change.kind === 'whole') {
		return change.text;
	}

	if (change.kind === 'erase') {
		return undefined;
	}

	if (change.kind === 'projects') {
		return mergedProjects(saved, change.text);
	}

	const versions = parsed<StoredVersions>(saved) ?? {};

	return JSON.stringify(
		change.kind === 'version'
			? withVersion(versions, change.addon, change.version)
			: withoutVersions(versions, change.addon),
	);
}
