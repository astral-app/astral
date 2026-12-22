import { cell } from '~/studio/cell';
import type { Session } from '~/studio/session';

export type ProfiledFunction = {
	name: string;
	chunk: string;
	line: number;
	self: number;
	total: number;
};

export type HotLine = { chunk: string; line: number; samples: number };

export type MemorySample = { at: number; plugin: string; bytes: number };

export type HeapKind = { kind: string; count: number; bytes: number };

export type HeapTable = { path: string; entries: number; bytes: number; count: number };

export type HeapSnapshot = {
	heap_bytes: number;
	kinds: HeapKind[];
	tables: HeapTable[];
	truncated: boolean;
	error?: string;
};

function failedReport(error: string): InstrumentReport {
	return { samples: 0, functions: [], lines: [], coverage: {}, memory: [], error };
}

export type InstrumentReport = {
	samples: number;
	functions: ProfiledFunction[];
	lines: HotLine[];
	coverage: Record<string, Record<string, number>>;
	memory: MemorySample[];
	error?: string;
};

const NO_LINES = new Map<number, number>();

/** Samples where the addon spends its instructions, counts the lines that ran and follows each addon's Lua heap. */
export class Instruments {
	#running = cell(false);
	#report = cell<InstrumentReport | undefined>(undefined);
	#error = cell<string | undefined>(undefined);
	#heap = cell<HeapSnapshot | undefined>(undefined);

	/** @returns The last heap snapshot. */
	get heap(): HeapSnapshot | undefined {
		return this.#heap.get();
	}

	/**
	 * Walks the addon's Lua heap from its globals: objects by kind and its largest tables by path.
	 * @param session The session whose phone runs the addon.
	 * @param plugin The addon's id.
	 */
	async snapshotHeap(session: Session, plugin: string) {
		const snapshot = await session.control
			.instrument<HeapSnapshot>('heap', plugin)
			.catch((error: Error): HeapSnapshot => ({
				heap_bytes: 0,
				kinds: [],
				tables: [],
				truncated: false,
				error: error.message,
			}));

		this.#error.set(snapshot.error);
		this.#heap.set(snapshot.error ? undefined : snapshot);
	}

	/** @returns Whether the phone is measuring now. */
	get running(): boolean {
		return this.#running.get();
	}

	/** @returns What the last measurement found. */
	get report(): InstrumentReport | undefined {
		return this.#report.get();
	}

	/** @returns Why the last start or stop failed. */
	get error(): string | undefined {
		return this.#error.get();
	}

	/**
	 * How often each line of a chunk ran in the last measurement.
	 * @param chunk The chunk, the addon's id for its main.lua.
	 * @returns Runs by line number.
	 */
	coverageOf(chunk: string): Map<number, number> {
		const lines = this.report?.coverage[chunk];

		return lines
			? new Map(Object.entries(lines).map(([line, runs]) => [Number(line), runs]))
			: NO_LINES;
	}

	/**
	 * Starts measuring.
	 * @param session The session whose phone to measure.
	 * @param fromLaunch Restart the addon first, so its start-up code is measured too.
	 */
	async start(session: Session, fromLaunch: boolean) {
		this.#error.set(undefined);

		try {
			const reply = await session.control.instrument<{ error?: string }>('start');

			if (reply.error) {
				throw new Error(reply.error);
			}

			this.#running.set(true);

			if (fromLaunch) {
				await session.control.reload();
			}
		} catch (error) {
			this.#running.set(false);
			this.#error.set((error as Error).message);
		}
	}

	/**
	 * Stops measuring and keeps what was found.
	 * @param session The session being measured.
	 */
	async stop(session: Session) {
		const report = await session.control
			.instrument<InstrumentReport>('stop')
			.catch((error: Error) => failedReport(error.message));

		this.#running.set(false);
		this.#error.set(report.error);
		this.#report.set(report.error ? undefined : report);
	}

	/** Forgets the last measurement. */
	clear() {
		this.#report.set(undefined);
		this.#heap.set(undefined);
		this.#error.set(undefined);
	}
}
