type PressureState = 'nominal' | 'fair' | 'serious' | 'critical';

type Observer = {
	observe(source: 'cpu', options: { sampleInterval: number }): Promise<void>;
	disconnect(): void;
};

type ObserverClass = new (told: (records: { state: PressureState }[]) => void) => Observer;

const SAMPLE_MS = 2000;

/** Follows how busy the computer is, where the browser tells. */
export class Pressure {
	#observer: Observer | undefined;
	#isStrained = false;
	#waiting: (() => void)[] = [];

	/** @param observer The browser's observer, undefined where it has none. */
	constructor(
		observer = (globalThis as { PressureObserver?: ObserverClass }).PressureObserver,
	) {
		if (!observer) {
			return;
		}

		this.#observer = new observer((records) => {
			const state = records.at(-1)?.state;

			this.#isStrained = state === 'serious' || state === 'critical';
			this.#release();
		});
		void this.#observer
			.observe('cpu', { sampleInterval: SAMPLE_MS })
			.catch(() => undefined);
	}

	/** @returns Once the computer has room again, at once where nothing is known. */
	eased(): Promise<void> {
		return this.#isStrained
			? new Promise((resolve) => this.#waiting.push(resolve))
			: Promise.resolve();
	}

	/** Stops following and lets go of everyone who waits. */
	stop() {
		this.#observer?.disconnect();
		this.#isStrained = false;
		this.#release();
	}

	#release() {
		if (!this.#isStrained) {
			this.#waiting.splice(0).forEach((resolve) => resolve());
		}
	}
}
