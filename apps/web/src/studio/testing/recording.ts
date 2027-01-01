import { cell } from '~/studio/cell';
import type { PhoneControl } from '~/studio/phone-control';
import type { Block, Edit, Timeline, Track } from '~/studio/engine/rust/phone-timeline.gen';
import type { Outcome, Progress } from '~/studio/engine/rust/phone-timeline-play.gen';
import type { Edited } from '~/studio/engine/rust/studio-phone.gen';

export type { Block, Edit, Outcome, Progress, Timeline, Track };

export const TRACKS: { track: Track; label: string }[] = [
	{ track: 'taps', label: 'Taps' },
	{ track: 'people', label: 'People' },
	{ track: 'network', label: 'Network' },
	{ track: 'time', label: 'Time' },
];

const STORAGE_KEY = 'astral.studio.recording';
const MOST_UNDO = 100;
const POLL_MS = 100;
const SHORTEST_SECONDS = 5;
const SPARE_SECONDS = 2;
const SNAP_SECONDS = 0.05;

/**
 * How many seconds the strip has room for.
 * @param blocks The blocks.
 * @returns The seconds, with room after the last block to drag it on.
 */
export function stripSeconds(blocks: readonly Block[]): number {
	const end = Math.max(0, ...blocks.map((block) => block.at + block.seconds));

	return Math.max(SHORTEST_SECONDS, Math.ceil(end + SPARE_SECONDS));
}

/**
 * Where a dragged block lands.
 * @param at Where it was, in seconds.
 * @param moved How far the pointer went, in pixels.
 * @param scale Pixels per second.
 * @returns The time, never before the start.
 */
export function draggedTo(at: number, moved: number, scale: number): number {
	const landed = Math.round((at + moved / scale) / SNAP_SECONDS) * SNAP_SECONDS;

	return Math.max(0, Number(landed.toFixed(2)));
}

/** A recorded session open as a timeline. The scenario file's text is the truth; the engine reads and edits it. */
export class Recording {
	#control: PhoneControl;
	#text = cell('');
	#timeline = cell<Timeline | null>(null);
	#progress = cell<Progress | null>(null);
	#problem = cell('');
	#undo = cell<string[]>([]);
	#polling = 0;

	constructor(control: PhoneControl) {
		this.#control = control;
	}

	get text(): string {
		return this.#text.get();
	}

	get blocks(): readonly Block[] {
		return this.#timeline.get()?.blocks ?? [];
	}

	get name(): string {
		return this.#timeline.get()?.name ?? '';
	}

	/** How far playing has come, or null before it was played. */
	get progress(): Progress | null {
		return this.#progress.get();
	}

	get problem(): string {
		return this.#problem.get();
	}

	get canUndo(): boolean {
		return this.#undo.get().length > 0;
	}

	#show(edited: Edited) {
		this.#text.set(edited.text);
		this.#timeline.set(edited.timeline);
		this.#progress.set(null);
		this.#problem.set('');
		localStorage.setItem(STORAGE_KEY, edited.text);
	}

	async #ask(command: Parameters<PhoneControl['timeline']>[0]): Promise<boolean> {
		try {
			this.#show((await this.#control.timeline(command)) as Edited);

			return true;
		} catch (error) {
			this.#problem.set(error instanceof Error ? error.message : String(error));

			return false;
		}
	}

	#keep(before: string) {
		this.#undo.set([...this.#undo.get(), before].slice(-MOST_UNDO));
	}

	/** Opens the recording from the last visit, when nothing is open. */
	async restore() {
		const saved = localStorage.getItem(STORAGE_KEY);

		if (saved && !this.text) {
			await this.#ask({ command: 'read', text: saved });
		}
	}

	/**
	 * Opens a scenario.
	 * @param text Its TOML.
	 */
	async open(text: string) {
		const before = this.text;

		if ((await this.#ask({ command: 'read', text })) && before) {
			this.#keep(before);
		}
	}

	/**
	 * Changes one block.
	 * @param edit What to change.
	 */
	async edit(edit: Edit) {
		const before = this.text;

		if ((await this.#ask({ command: 'edit', text: before, edit })) && this.text !== before) {
			this.#keep(before);
		}
	}

	/** Takes the last change back. */
	async undo() {
		const before = this.#undo.get().at(-1);

		if (before !== undefined) {
			this.#undo.set(this.#undo.get().slice(0, -1));
			await this.#ask({ command: 'read', text: before });
		}
	}

	/** Plays it on the phone as it stands. */
	async play() {
		this.#polling += 1;
		const polling = this.#polling;

		try {
			this.#progress.set(
				(await this.#control.timeline({
					command: 'play',
					text: this.text,
					plugin: this.#control.addonId,
				})) as Progress,
			);
		} catch (error) {
			this.#problem.set(error instanceof Error ? error.message : String(error));

			return;
		}

		while (polling === this.#polling && this.progress?.playing) {
			await new Promise((resolve) => setTimeout(resolve, POLL_MS));
			const progress = await this.#control
				.timeline({ command: 'progress' })
				.catch(() => null);

			if (polling === this.#polling) {
				this.#progress.set(progress as Progress | null);
			}
		}
	}

	/** Stops playing. */
	async stop() {
		this.#polling += 1;
		this.#progress.set(null);
		await this.#control.timeline({ command: 'stop' }).catch(() => null);
	}
}
