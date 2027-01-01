import type { JsonObject } from '~/json';
import { cell } from '~/studio/cell';

export type LiveValue = { name: string; value: string };

/** The values a line had in its last run, and how often it ran. */
export type LiveLine = { runs: number; values: LiveValue[] };

export type EarlierRun = { run: number; values: LiveValue[] };

export type LiveChanges = {
	watching: boolean;
	revision?: number;
	restarted?: boolean;
	lines?: (LiveLine & { chunk: string; line: number })[];
	/** What each file holds, told when the addon starts. */
	written?: Record<string, Written> | null;
	followed?: Worth[];
};

type Written = { lines: number[]; functions: { name: string; from: number; to: number }[] };

/** What an expression is worth now, or why that can't be told. */
type Worth = { text: string; value?: string; problem?: string };

/** An expression that is read again and again, with the values it had before, newest first. */
export type Followed = Worth & { earlier: string[] };

/** The lines that have not run since the addon started, and how many of them each function has. */
export type Unran = {
	lines: number[];
	functions: { line: number; missing: number; all: number }[];
};

type Asks = <T>(command: 'values' | 'earlier' | 'follow', about: JsonObject) => Promise<T>;

const NO_LINES: ReadonlyMap<number, LiveLine> = new Map();
const NO_UNRAN: Unran = { lines: [], functions: [] };
const MOST_EARLIER = 5;

/** The last values beside each line of the addon, kept up to date while the phone is used. */
export class LiveValues {
	#shown = cell(false);
	#chunks = cell<ReadonlyMap<string, ReadonlyMap<number, LiveLine>>>(new Map());
	#written = cell<Record<string, Written>>({});
	#followed = cell<Followed[]>([]);
	#revision = 0;

	/** @param ask Asks the phone about the values it keeps. */
	constructor(private readonly ask: Asks) {}

	/** Whether the values are wanted. */
	get shown(): boolean {
		return this.#shown.get();
	}
	set shown(value: boolean) {
		this.#shown.set(value);
		this.clear();
	}

	/** Whether the phone has to keep values, for the editor or for an expression. */
	get wanted(): boolean {
		return this.shown || this.followed.length > 0;
	}

	/** The followed expressions with what they are worth. */
	get followed(): Followed[] {
		return this.#followed.get();
	}

	/** The followed expressions as they were written. */
	get expressions(): string[] {
		return this.followed.map(({ text }) => text);
	}

	/**
	 * Follows an expression, unless it is followed already.
	 * @param text The expression, such as `#waiting`.
	 */
	follow(text: string) {
		if (!this.expressions.includes(text)) {
			this.#followed.set([...this.followed, { text, earlier: [] }]);
		}
	}

	/**
	 * Stops following an expression.
	 * @param text The expression.
	 */
	unfollow(text: string) {
		this.#followed.set(this.followed.filter((followed) => followed.text !== text));
	}

	/**
	 * The lines of a file that have code and have not run since the addon started.
	 * @param chunk The file's chunk.
	 * @returns The lines, and the functions they are in.
	 */
	unranOf(chunk: string): Unran {
		const written = this.#written.get()[chunk];

		if (!this.shown || !written) {
			return NO_UNRAN;
		}

		const ran = this.linesOf(chunk);
		const lines = written.lines.filter((line) => !ran.has(line));
		const within = (all: number[], from: number, to: number) =>
			all.filter((line) => line > from && line <= to).length;
		const functions = written.functions
			.map(({ from, to }) => ({
				line: from,
				missing: within(lines, from, to),
				all: within(written.lines, from, to),
			}))
			.filter(({ missing }) => missing > 0);

		return { lines, functions };
	}

	/**
	 * The values beside a file's lines.
	 * @param chunk The file's chunk, the addon's id for its main.lua.
	 * @returns The lines that ran, by number.
	 */
	linesOf(chunk: string): ReadonlyMap<number, LiveLine> {
		return (this.shown && this.#chunks.get().get(chunk)) || NO_LINES;
	}

	/** Forgets what was read, for a phone that starts anew. */
	clear() {
		this.#revision = 0;
		this.#chunks.set(new Map());
		this.#written.set({});
	}

	async #note(worth: Worth[]) {
		const isSame =
			worth.length === this.followed.length &&
			worth.every(({ text }) => this.expressions.includes(text));

		if (!isSame) {
			await this.ask('follow', { expressions: this.expressions });

			return;
		}

		const next = this.followed.map((known) => {
			const now = worth.find(({ text }) => text === known.text) ?? known;

			return known.value === undefined || known.value === now.value
				? { ...now, earlier: known.earlier }
				: { ...now, earlier: [known.value, ...known.earlier].slice(0, MOST_EARLIER) };
		});

		if (JSON.stringify(next) !== JSON.stringify(this.followed)) {
			this.#followed.set(next);
		}
	}

	/** Reads the lines that ran since the last read. */
	async read() {
		const changes = await this.ask<LiveChanges>('values', { seen: this.#revision });

		if (!changes.watching) {
			return;
		}

		await this.#note(changes.followed ?? []);

		if (changes.revision === this.#revision) {
			return;
		}

		if (changes.restarted) {
			this.#written.set(changes.written ?? {});
		}

		const chunks = new Map(
			changes.restarted
				? []
				: [...this.#chunks.get()].map(([chunk, lines]) => [chunk, new Map(lines)] as const),
		);

		for (const { chunk, line, runs, values } of changes.lines ?? []) {
			const lines = chunks.get(chunk) ?? new Map<number, LiveLine>();

			chunks.set(chunk, lines.set(line, { runs, values }));
		}

		this.#revision = changes.revision ?? 0;
		this.#chunks.set(chunks);
	}

	/**
	 * The values a line had before its last run.
	 * @param chunk The file's chunk.
	 * @param line The line.
	 * @returns The runs whose values differed, newest first.
	 */
	earlier(chunk: string, line: number): Promise<EarlierRun[]> {
		return this.ask<EarlierRun[]>('earlier', { chunk, line });
	}
}
