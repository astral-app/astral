import { cell } from '~/studio/cell';

const STORAGE_KEY = 'astral.studio.accepted';

type Stored = Record<string, string[]>;

function readStored(): Stored {
	try {
		return JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}') as Stored;
	} catch {
		return {};
	}
}

/** The findings an author said are meant to be that way, kept in this browser. */
export class AcceptedFindings {
	#all = cell<Stored>(readStored());

	/**
	 * Whether the author accepted a finding.
	 * @param plugin The addon's id.
	 * @param finding The finding's name.
	 * @returns Whether it was accepted.
	 */
	has(plugin: string, finding: string): boolean {
		return this.#all.get()[plugin]?.includes(finding) ?? false;
	}

	/**
	 * Accepts a finding, or takes that back.
	 * @param plugin The addon's id.
	 * @param finding The finding's name.
	 * @param accepted Whether it is meant to be that way.
	 */
	set(plugin: string, finding: string, accepted: boolean) {
		const all = this.#all.get();
		const others = (all[plugin] ?? []).filter((known) => known !== finding);
		const next = { ...all, [plugin]: accepted ? [...others, finding] : others };

		this.#all.set(next);

		try {
			localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
		} catch (error) {
			console.warn(`Failed to keep the accepted finding ${finding}:`, error);
		}
	}
}
