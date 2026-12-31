import type { Argument, Call, Function as Named } from '~/studio/engine/rust/lua-pins.gen';
import type { Made } from '~/studio/engine/rust/phone-pinned.gen';
import type { CaughtCall } from '~/studio/engine/rust/studio-phone.gen';
import { cell } from '~/studio/cell';

import type { LiveLine } from './live-values';

/** A function of one of the plugin's files. */
export type PinTarget = Named & { path: string };

/** A real call, kept to be made again after every edit. */
export type Pin = { target: PinTarget; call: Call };

/** How the studio asks its phones about pinned calls. */
export type PinPhones = {
	wait(target: PinTarget): Promise<void>;
	caught(): Promise<CaughtCall>;
	forget(): Promise<void>;
	make(pin: Pin): Promise<Made>;
	test(pin: Pin): Promise<string>;
};

type Reading = { name: string; before: string; now: string };

const NO_LINES: ReadonlyMap<number, LiveLine> = new Map();

/**
 * Shows an argument of a pinned call.
 * @param argument The argument.
 * @returns Its name and value.
 */
export function argumentText(argument: Argument): string {
	return `${argument.name} = ${argument.shared}`;
}

/**
 * Tells what a call gave back.
 * @param made The call.
 * @returns The values as Lua code, or what stands in their place.
 */
export function returnedText(made: Made): string {
	if (made.error !== null) {
		return made.error;
	}

	if (made.returned.length === 0) {
		return 'nothing';
	}

	return made.returned.map((value) => value.code ?? value.problem ?? 'nil').join(', ');
}

/**
 * Lists what a function read besides its arguments, with the value of the pinned call and of the last run.
 * @param pin The pinned call.
 * @param made The last run.
 * @returns The values, by name.
 */
export function readings(pin: Pin, made: Made): Reading[] {
	const names = new Set([...Object.keys(pin.call.state), ...Object.keys(made.state)]);

	return [...names].toSorted().map((name) => ({
		name,
		before: pin.call.state[name] ?? 'nil',
		now: made.state[name] ?? 'nil',
	}));
}

/** One pinned call: waits for it, makes it again on an unseen phone and keeps what came of it. */
export class Pins {
	readonly #waiting = cell<PinTarget | null>(null);
	readonly #pin = cell<Pin | null>(null);
	readonly #made = cell<Made | null>(null);
	readonly #lines = cell<ReadonlyMap<number, LiveLine>>(NO_LINES);
	readonly #running = cell(false);
	readonly #problem = cell('');
	private latest = 0;
	private busy = false;
	private again = false;

	constructor(private readonly phones: PinPhones) {}

	/** @returns The function whose next call is waited for. */
	get waiting(): PinTarget | null {
		return this.#waiting.get();
	}

	/** @returns The pinned call. */
	get pin(): Pin | null {
		return this.#pin.get();
	}

	/** @returns What came of making the call the last time. */
	get made(): Made | null {
		return this.#made.get();
	}

	/** @returns True while the unseen phone makes the call. */
	get running(): boolean {
		return this.#running.get();
	}

	/** @returns Why the call could not be pinned or made, or an empty text. */
	get problem(): string {
		return this.#problem.get();
	}

	/**
	 * The values each line of a file held in the last run.
	 * @param path The file.
	 * @returns The values by line, or nothing when no call into the file is pinned.
	 */
	linesOf(path: string): ReadonlyMap<number, LiveLine> | undefined {
		return this.pin?.target.path === path ? this.#lines.get() : undefined;
	}

	/**
	 * Waits for the next call of a function.
	 * @param target The function.
	 */
	async wait(target: PinTarget) {
		this.clear();
		await this.phones.wait(target);
		this.#waiting.set(target);
	}

	/** Looks whether the call came, and makes it on the unseen phone when it did. */
	async look() {
		const target = this.waiting;

		if (!target) {
			return;
		}

		const { call, problem, is_waiting: isWaiting } = await this.phones.caught();

		if (this.waiting !== target) {
			return;
		}

		if (!call && !problem) {
			if (!isWaiting) {
				await this.phones.wait(target);
			}

			return;
		}

		this.#waiting.set(null);
		void this.phones.forget();

		if (call) {
			this.#pin.set({ target, call });
			await this.make();
		} else {
			this.#problem.set(`${problem}.`);
		}
	}

	/** Follows an edit: makes the pinned call again, or waits for the function where it stands now. */
	async edited() {
		if (this.waiting) {
			await this.phones.wait(this.waiting);
		} else if (this.pin) {
			await this.make();
		}
	}

	/** Makes the pinned call with the plugin as it is written now. A call asked for meanwhile follows. */
	async make() {
		if (this.busy) {
			this.again = true;
			return;
		}

		this.busy = true;
		this.#running.set(true);

		do {
			this.again = false;
			await this.makeOnce();
		} while (this.again);

		this.busy = false;
		this.#running.set(false);
	}

	private async makeOnce() {
		const pin = this.pin;
		const mine = this.latest;

		if (!pin) {
			return;
		}

		const made = await this.phones.make(pin).catch((error: Error) => error);

		if (mine !== this.latest) {
			return;
		}

		if (made instanceof Error) {
			this.#problem.set(made.message);
			this.#lines.set(NO_LINES);
			this.#made.set(null);
			return;
		}

		this.#problem.set('');
		this.#lines.set(
			new Map(made.values.map(({ line, values }) => [line, { runs: 1, values }] as const)),
		);
		this.#made.set(made);
	}

	/**
	 * Writes the pinned call as a test, without private values.
	 * @returns The test, or nothing when no call is pinned.
	 */
	async test(): Promise<string | undefined> {
		return this.pin ? this.phones.test(this.pin) : undefined;
	}

	/** Lets go of the pinned call, or stops waiting for one. */
	clear() {
		if (this.waiting) {
			void this.phones.forget();
		}

		this.latest += 1;
		this.#waiting.set(null);
		this.#pin.set(null);
		this.#made.set(null);
		this.#lines.set(NO_LINES);
		this.#problem.set('');
	}
}
