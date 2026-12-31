import { cell } from './cell';
import type { Positions } from './flow/scene';
import type { AddonFile } from './workspace/addon-files';
import type { PluginFiles } from './workspace/plugin-files';

const MOST_STEPS = 200;
const SAME_BURST_MS = 900;
const LONGEST_BURST_MS = 6000;

export type EditState = {
	source: string;
	files: PluginFiles;
	/** Its pictures and sounds. */
	media: AddonFile[];
	positions: Positions;
	path: string;
	/** Where the state is among the edits shared with another studio. */
	depth?: number;
};
export type EditStep<S = EditState> = { label: string; at: number; state: S };
export type Change = { label: string; burst?: string };
/** Something whose changes the undo buttons step through. */
export type Undoable = {
	edits: () => Pick<EditHistory<object>, 'past' | 'future'>;
	undo: () => void;
	redo: () => void;
	/** Goes some changes back, or forward when negative. */
	travel: (steps: number) => void;
};
type Rules<S> = {
	/** Whether two states are the same, so nothing changed between them. */
	same: (first: S, second: S) => boolean;
	/** Whether the states together take too much memory, so the oldest step goes. */
	tooLarge?: (states: S[]) => boolean;
	/** Told which states are gone for good. */
	forgotten?: (states: S[]) => void;
};

/**
 * Whether two states of a plugin hold the same code, files and flow.
 * @param first One state.
 * @param second The other.
 * @returns True when nothing changed between them.
 */
export function samePlugin(first: EditState, second: EditState): boolean {
	return (
		first.source === second.source &&
		first.files === second.files &&
		first.media === second.media &&
		first.positions === second.positions
	);
}

/** Every change made to the open addon since it was opened, to step back and forward through. */
export class EditHistory<S = EditState> {
	readonly #past = cell<EditStep<S>[]>([]);
	readonly #future = cell<EditStep<S>[]>([]);
	private burst: { name: string; from: number; last: number } | undefined;

	constructor(
		private readonly now: () => S,
		private readonly rules: Rules<S>,
		private readonly clock: () => number = Date.now,
	) {}

	/** @returns The changes that can be undone, oldest first. */
	get past(): EditStep<S>[] {
		return this.#past.get();
	}

	/** @returns The changes that can be redone, the next one last. */
	get future(): EditStep<S>[] {
		return this.#future.get();
	}

	/** Forgets every step, for another addon. */
	clear() {
		const steps = [...this.past, ...this.future];

		this.burst = undefined;
		this.#past.set([]);
		this.#future.set([]);
		this.forget(steps);
	}

	/** @returns The addon after every change, oldest first, with those undone last. */
	get states(): S[] {
		return [
			...this.past.map(({ state }) => state),
			this.now(),
			...this.future.map(({ state }) => state).toReversed(),
		];
	}

	/**
	 * Marks where each state is among the shared edits.
	 * @param depths One depth per entry of `states`.
	 */
	place(depths: number[]) {
		const { past, future } = this;
		const placed = (step: EditStep<S>, index: number): EditStep<S> => ({
			...step,
			state: { ...step.state, depth: depths[index] },
		});

		this.#past.set(past.map(placed));
		this.#future.set(
			future.map((step, index) => placed(step, past.length + future.length - index)),
		);
	}

	/**
	 * Makes a change that can be undone.
	 * @param change What to call it, and the burst it belongs to, so quick changes in a row undo together.
	 * @param make Makes the change.
	 */
	change({ label, burst }: Change, make: () => void) {
		const state = this.now();

		make();

		if (this.rules.same(state, this.now())) {
			return;
		}

		const at = this.clock();
		const running = this.burst;
		const joins =
			burst !== undefined &&
			running?.name === burst &&
			at - running.last < SAME_BURST_MS &&
			at - running.from < LONGEST_BURST_MS &&
			this.past.length > 0 &&
			this.future.length === 0;

		const undone = this.future;

		this.#future.set([]);
		this.forget(undone);

		if (joins && running) {
			running.last = at;

			return;
		}

		this.burst = burst === undefined ? undefined : { name: burst, from: at, last: at };
		this.#past.set([...this.past, { label, at, state }]);
		this.trim();
	}

	private trim() {
		const dropped: EditStep<S>[] = [];

		while (
			this.past.length > MOST_STEPS ||
			(this.past.length > 1 && this.rules.tooLarge?.(this.states))
		) {
			dropped.push(this.past[0]);
			this.#past.set(this.past.slice(1));
		}

		this.forget(dropped);
	}

	private forget(steps: EditStep<S>[]) {
		if (steps.length > 0) {
			this.rules.forgotten?.(steps.map(({ state }) => state));
		}
	}

	/**
	 * Takes the last change back.
	 * @returns What the addon was before it, or nothing when there is none.
	 */
	undo(): S | undefined {
		const step = this.past.at(-1);

		if (!step) {
			return undefined;
		}

		this.burst = undefined;
		this.#future.set([...this.future, { ...step, state: this.now() }]);
		this.#past.set(this.past.slice(0, -1));

		return step.state;
	}

	/**
	 * Makes the change that was undone last again.
	 * @returns What the addon was after it, or nothing when there is none.
	 */
	redo(): S | undefined {
		const step = this.future.at(-1);

		if (!step) {
			return undefined;
		}

		this.burst = undefined;
		this.#past.set([...this.past, { ...step, state: this.now() }]);
		this.#future.set(this.future.slice(0, -1));

		return step.state;
	}
}
