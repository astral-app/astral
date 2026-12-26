import type { Version } from './history';
import { askRules } from './project-rules';

export type StoredVersions = Record<string, Version[]>;

/** One write to a studio file, which keeps what other tabs wrote to it since this one read it. */
export type StoredChange =
	| { kind: 'whole'; text: string }
	| { kind: 'erase' }
	| { kind: 'projects'; text: string }
	| { kind: 'version'; addon: string; version: Version }
	| { kind: 'forget'; addon: string };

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

	return askRules('change', { saved, change, now_ms: Date.now() }) ?? undefined;
}
