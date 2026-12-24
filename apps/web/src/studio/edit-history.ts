import { cell } from './cell';
import type { Positions } from './flow/scene';
import type { PluginFiles } from './workspace/plugin-files';

const MOST_STEPS = 200;
const SAME_BURST_MS = 900;
const LONGEST_BURST_MS = 6000;

export type EditState = {
	source: string;
	files: PluginFiles;
	positions: Positions;
	path: string;
	/** Where the state is among the edits shared with another studio. */
	depth?: number;
};
export type EditStep = { label: string; at: number; state: EditState };
type Change = { label: string; burst?: string };

function sameState(first: EditState, second: EditState): boolean {
	return (
		first.source === second.source &&
		first.files === second.files &&
		first.positions === second.positions
	);
}

/** Every change made to the open plugin since it was opened, to step back and forward through. */
export class EditHistory {
	readonly #past = cell<EditStep[]>([]);
	readonly #future = cell<EditStep[]>([]);
	private burst: { name: string; from: number; last: number } | undefined;

	constructor(
		private readonly now: () => EditState,
		private readonly clock: () => number = Date.now,
	) {}

	/** @returns The changes that can be undone, oldest first. */
	get past(): EditStep[] {
		return this.#past.get();
	}

	/** @returns The changes that can be redone, the next one last. */
	get future(): EditStep[] {
		return this.#future.get();
	}

	/** Forgets every step, for another plugin. */
	clear() {
		this.burst = undefined;
		this.#past.set([]);
		this.#future.set([]);
	}

	/** @returns The plugin after every change, oldest first, with those undone last. */
	get states(): EditState[] {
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
		const placed = (step: EditStep, index: number): EditStep => ({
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

		if (sameState(state, this.now())) {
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

		this.#future.set([]);

		if (joins && running) {
			running.last = at;

			return;
		}

		this.burst = burst === undefined ? undefined : { name: burst, from: at, last: at };
		this.#past.set([...this.past, { label, at, state }].slice(-MOST_STEPS));
	}

	/**
	 * Takes the last change back.
	 * @returns What the plugin was before it, or nothing when there is none.
	 */
	undo(): EditState | undefined {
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
	 * @returns What the plugin was after it, or nothing when there is none.
	 */
	redo(): EditState | undefined {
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
