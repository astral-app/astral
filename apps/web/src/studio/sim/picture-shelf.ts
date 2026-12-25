const RETRY_MS = [2_000, 10_000, 60_000];
const UNSEEN_MS = 120_000;
const SWEEP_MS = 60_000;

type Failure = { times: number; until: number };

export type ShelfOptions = {
	/** Fetches a picture and puts it on the GPU. Rejects when it could not be fetched. */
	load: (source: string) => Promise<void>;
	/** Takes a picture off the GPU. */
	drop: (source: string) => void;
	/** Asks everyone to load what they still miss. */
	again: () => void;
};

export type PictureShelf = {
	/** Loads a picture unless it is here, on its way, or failed a moment ago. Resolves to whether it arrived. */
	want: (source: string) => Promise<boolean>;
	/** Says which pictures an owner shows now, so they are kept. */
	show: (owner: object, sources: string[]) => void;
	/** Forgets an owner, whose pictures may go once nobody has shown them for a while. */
	leave: (owner: object) => void;
	/** Lets everything that failed be loaded again right away. */
	forgive: () => void;
	/** Drops what nobody has shown for a while. */
	sweep: () => void;
};

/**
 * Keeps the pictures of the simulated phone: loads each once, tries failed ones again, and drops those nobody
 * has shown for two minutes.
 * @param options How pictures are loaded and dropped.
 * @returns The shelf.
 */
export function createPictureShelf({ load, drop, again }: ShelfOptions): PictureShelf {
	const lastShown = new Map<string, number>();
	const arriving = new Map<string, Promise<boolean>>();
	const failures = new Map<string, Failure>();
	const shown = new Map<object, string[]>();
	let sweeping: ReturnType<typeof setTimeout> | undefined;

	function noteFailure(source: string) {
		const times = (failures.get(source)?.times ?? 0) + 1;
		const wait = RETRY_MS[Math.min(times, RETRY_MS.length) - 1]!;

		failures.set(source, { times, until: Date.now() + wait });

		if (times <= RETRY_MS.length) {
			setTimeout(again, wait);
		}
	}

	async function fetchOnce(source: string): Promise<boolean> {
		try {
			await load(source);
			failures.delete(source);
			lastShown.set(source, Date.now());
			sweepLater();

			return true;
		} catch {
			noteFailure(source);

			return false;
		} finally {
			arriving.delete(source);
		}
	}

	function want(source: string): Promise<boolean> {
		const isResting = (failures.get(source)?.until ?? 0) > Date.now();

		if (lastShown.has(source) || isResting) {
			return Promise.resolve(false);
		}

		const pending = arriving.get(source) ?? fetchOnce(source);

		if (!arriving.has(source)) {
			arriving.set(source, pending);
		}

		return pending;
	}

	function stamp(sources: string[]) {
		for (const source of sources) {
			if (lastShown.has(source)) {
				lastShown.set(source, Date.now());
			}
		}
	}

	function sweep() {
		shown.forEach(stamp);

		for (const [source, at] of lastShown) {
			if (Date.now() - at >= UNSEEN_MS) {
				lastShown.delete(source);
				drop(source);
			}
		}

		const inUse = new Set([...shown.values()].flat());

		if ([...lastShown.keys()].some((source) => !inUse.has(source))) {
			sweepLater();
		}
	}

	function sweepLater() {
		sweeping ??= setTimeout(() => {
			sweeping = undefined;
			sweep();
		}, SWEEP_MS);
	}

	function show(owner: object, sources: string[]) {
		stamp(shown.get(owner) ?? []);
		shown.set(owner, sources);
		stamp(sources);
		sweepLater();
	}

	function leave(owner: object) {
		stamp(shown.get(owner) ?? []);
		shown.delete(owner);
		sweepLater();
	}

	return { want, show, leave, forgive: () => failures.clear(), sweep };
}
