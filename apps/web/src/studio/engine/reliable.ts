import type { Pluto } from './pluto';

const PANIC = /panicked at/;
const PANIC_LINES = 2;
const INPUT_SHOWN = 200;
const SPARES = 2;

/** A crash inside the engine: what went wrong, and the input that did it. */
export class EngineCrash extends Error {
	constructor(
		readonly reason: string,
		readonly tool: string,
		readonly input: string,
	) {
		super(
			`The studio's engine crashed in ${tool} and was started again: ${reason}. It was working on: ${shortened(input)}`,
		);
		this.name = 'EngineCrash';
	}
}

function shortened(input: string): string {
	return input.length > INPUT_SHOWN ? `${input.slice(0, INPUT_SHOWN)}…` : input;
}

/**
 * Whether an error left the engine's memory in an unknown state, so nothing may use it again.
 * @param error What was thrown.
 * @returns True for a trap or a stack that ran out.
 */
export function brokeEngine(error: unknown): error is Error {
	return error instanceof WebAssembly.RuntimeError || error instanceof RangeError;
}

/** Remembers the reason a crashing engine prints. */
export class PanicNote {
	#lines?: string[];

	/**
	 * Reads a line the engine printed.
	 * @param line The line.
	 */
	hear(line: string) {
		if (PANIC.test(line)) {
			this.#lines = [];
		}

		if (this.#lines && this.#lines.length < PANIC_LINES) {
			this.#lines.push(line.trim());
		}
	}

	/**
	 * Why the engine crashed.
	 * @param error What was thrown.
	 * @returns The printed reason, or the error's own message.
	 */
	reason(error: Error): string {
		return this.#lines?.join(' ') || error.message;
	}
}

class Crash extends Error {}

type Running = { pluto: Pluto; panic: PanicNote };

export type EngineMaker = (print: (line: string) => void) => Promise<Pluto>;

/**
 * An engine that is thrown away when it crashes. A fresh one of a few made ahead of time gets back what the page had told
 * the old one, and repeats the call.
 */
export class ReliableEngine {
	#current?: Running;
	readonly #spares: Running[] = [];
	#preparing?: Promise<void>;
	#restoring = false;
	readonly #restorers = new Set<() => void>();

	constructor(
		private readonly make: EngineMaker,
		private readonly print: (line: string) => void,
	) {}

	/** Starts the first engine. */
	async start(): Promise<void> {
		this.#current = await this.#made();
		void this.#prepare();
	}

	/**
	 * Tells a fresh engine what the crashed one knew.
	 * @param restore Runs each time the engine was replaced.
	 * @returns Stops it.
	 */
	onReplaced(restore: () => void): () => void {
		this.#restorers.add(restore);

		return () => this.#restorers.delete(restore);
	}

	/**
	 * Runs something in the engine, and once more in a fresh one if it crashes.
	 * @param tool What runs, to name in a crash.
	 * @param input What it works on, to show in a crash.
	 * @param use The call. Throws an EngineCrash when it crashes twice.
	 * @returns What the call returns.
	 */
	run<T>(tool: string, input: () => string, use: (pluto: Pluto) => T): T {
		try {
			return this.#attempt(use);
		} catch (error) {
			if (!(error instanceof Crash)) {
				throw error;
			}

			return this.#again(new EngineCrash(error.message, tool, input()), use);
		}
	}

	#again<T>(crash: EngineCrash, use: (pluto: Pluto) => T): T {
		console.error(crash.message, { input: crash.input });

		if (this.#restoring || !this.#current) {
			throw crash;
		}

		this.#restore();

		if (!this.#current) {
			throw crash;
		}

		try {
			return this.#attempt(use);
		} catch (error) {
			if (!(error instanceof Crash)) {
				throw error;
			}

			if (this.#current) {
				this.#restore();
			}

			throw crash;
		}
	}

	#attempt<T>(use: (pluto: Pluto) => T): T {
		const running = this.#current;

		if (!running) {
			throw new Error('The studio’s engine is starting again. Try once more in a moment.');
		}

		try {
			return use(running.pluto);
		} catch (error) {
			if (!brokeEngine(error)) {
				throw error;
			}

			this.#current = this.#spares.shift();
			void this.#prepare();

			throw new Crash(running.panic.reason(error));
		}
	}

	#restore() {
		this.#restoring = true;

		for (const restore of this.#restorers) {
			const engine = this.#current;

			try {
				restore();
			} catch (error) {
				console.error('Failed to restore the studio engine:', error);
			}

			if (engine !== this.#current) {
				this.#restorers.delete(restore);
			}
		}

		this.#restoring = false;
	}

	#prepare(): Promise<void> {
		this.#preparing ??= this.#made()
			.then((fresh) => this.#keep(fresh))
			.catch((error: Error) => console.error('Failed to start a spare engine:', error))
			.finally(() => {
				this.#preparing = undefined;
			});

		return this.#preparing;
	}

	#keep(fresh: Running) {
		this.#preparing = undefined;

		if (this.#current) {
			this.#spares.push(fresh);
		} else {
			this.#current = fresh;
			this.#restore();
		}

		if (this.#spares.length < SPARES) {
			void this.#prepare();
		}
	}

	async #made(): Promise<Running> {
		const panic = new PanicNote();
		const pluto = await this.make((line) => {
			panic.hear(line);
			this.print(line);
		});

		return { pluto, panic };
	}
}
