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
};

type Asks = <T>(command: 'values' | 'earlier', about: JsonObject) => Promise<T>;

const NO_LINES: ReadonlyMap<number, LiveLine> = new Map();

/** The last values beside each line of the addon, kept up to date while the phone is used. */
export class LiveValues {
	#shown = cell(false);
	#chunks = cell<ReadonlyMap<string, ReadonlyMap<number, LiveLine>>>(new Map());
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

	/**
	 * The values beside a file's lines.
	 * @param chunk The file's chunk, the addon's id for its main.lua.
	 * @returns The lines that ran, by number.
	 */
	linesOf(chunk: string): ReadonlyMap<number, LiveLine> {
		return this.#chunks.get().get(chunk) ?? NO_LINES;
	}

	/** Forgets what was read, for a phone that starts anew. */
	clear() {
		this.#revision = 0;
		this.#chunks.set(new Map());
	}

	/** Reads the lines that ran since the last read. */
	async read() {
		const changes = await this.ask<LiveChanges>('values', { seen: this.#revision });

		if (!changes.watching || changes.revision === this.#revision) {
			return;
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
