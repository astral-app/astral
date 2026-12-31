import { EditHistory, type Change } from '~/studio/edit-history';

import { copied, filesHeld, sharing, stepBetween } from './builder-steps';
import type { Editable, Edited } from './editable';

const MOST_REMOVED_BYTES = 64 * 1024 * 1024;

export type BuilderState = {
	addon: Editable;
	/** The TOML someone typed for it, which may not parse. */
	text?: string;
};

function bytesOf(addons: Editable[]): number {
	return [...filesHeld(addons).values()].reduce((sum, file) => sum + file.bytes.length, 0);
}

/** Every change made in a builder since its addon was opened, with the files it removed until their step is gone. */
export class BuilderHistory {
	readonly edits: EditHistory<BuilderState>;
	private now: BuilderState;

	constructor(addon: Editable, clock?: () => number) {
		this.now = { addon: copied(addon) };
		this.edits = new EditHistory(
			() => this.now,
			{
				same: (first, second) => first.addon === second.addon && first.text === second.text,
				tooLarge: (states) =>
					bytesOf(states.map(({ addon: held }) => held)) - bytesOf([this.now.addon]) >
					MOST_REMOVED_BYTES,
				forgotten: (states) => this.release(states),
			},
			clock,
		);
	}

	/**
	 * Forgets every step, for the addon opened now.
	 * @param addon The addon.
	 */
	start(addon: Editable) {
		this.edits.clear();
		this.now = { addon: copied(addon) };
	}

	/**
	 * Takes an edit the builder made.
	 * @param edited The addon around the edit.
	 */
	record({ before, after, recorded }: Edited) {
		const from = sharing(before, this.now.addon);
		const to = sharing(after, from);

		this.now = from === this.now.addon ? this.now : { addon: from };

		if (recorded && to !== from) {
			this.edits.change(stepBetween(from, to), () => (this.now = { addon: to }));
		} else {
			this.now = to === from ? this.now : { addon: to };
		}
	}

	/**
	 * Takes a whole addon that replaced the one in the builder.
	 * @param change What the history calls it.
	 * @param addon The addon.
	 * @param text The TOML it was typed as.
	 */
	replace(change: Change, addon: Editable, text?: string) {
		const next = sharing(copied(addon), this.now.addon);

		this.edits.change(change, () => (this.now = { addon: next, text }));
	}

	/**
	 * Goes to a point in the history.
	 * @param steps How many changes to go back, or forward when negative.
	 * @returns The addon there, or nothing when it is where it was.
	 */
	travel(steps: number): BuilderState | undefined {
		const start = this.now;

		for (let left = Math.abs(steps); left > 0; left -= 1) {
			this.now = (steps > 0 ? this.edits.undo() : this.edits.redo()) ?? this.now;
		}

		return this.now === start
			? undefined
			: { addon: copied(this.now.addon), text: this.now.text };
	}

	private release(states: BuilderState[]) {
		const kept = filesHeld([...this.edits.states, this.now].map(({ addon }) => addon));

		for (const url of filesHeld(states.map(({ addon }) => addon)).keys()) {
			if (!kept.has(url)) {
				URL.revokeObjectURL(url);
			}
		}
	}
}
