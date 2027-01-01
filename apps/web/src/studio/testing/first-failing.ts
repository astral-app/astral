/** How a version does in the test: it passes, it fails as it does now, or it fails in another way. */
export type Verdict = 'passes' | 'fails' | 'unclear';

/** The last version that passes and the first that fails, with those between them that say nothing. */
export type Range = { good: number; bad: number };

/**
 * Forgets the line numbers of an error, which move with every edit.
 * @param error The error.
 * @returns Its first line without them.
 */
export function sameError(error: string): string {
	return (error.split('\n')[0] ?? '').replace(/:\d+/g, '').trim();
}

/**
 * Searches versions, oldest first, for the place where a test last began to fail. The last one is known to fail. It
 * looks back from there in growing steps, as an older mistake that was mended since is not the one to find.
 * @param count How many versions there are.
 * @param judge Tries the version at an index.
 * @param isStopped Whether to end early.
 * @returns The range, or nothing when the oldest version fails too or it was stopped.
 */
export async function firstFailing(
	count: number,
	judge: (index: number) => Promise<Verdict>,
	isStopped: () => boolean,
): Promise<Range | 'always' | undefined> {
	let bad = count - 1;
	let good = -1;
	const unclear = new Set<number>();

	for (let step = 1; good < 0 && bad > 0; step *= 2) {
		if (isStopped()) {
			return undefined;
		}

		const index = Math.max(0, count - 1 - step);
		const verdict = await judge(index);

		if (verdict === 'passes') {
			good = index;
		} else if (verdict === 'fails') {
			bad = index;
		} else {
			unclear.add(index);
		}

		if (index === 0) {
			break;
		}
	}

	for (let index = 1; good < 0 && index < bad; index += 1) {
		if (isStopped()) {
			return undefined;
		}

		if (!unclear.has(index) && (await judge(index)) === 'passes') {
			good = index;
		}
	}

	if (good < 0) {
		return 'always';
	}

	while (!isStopped()) {
		const middle = (good + bad) / 2;
		const open = Array.from({ length: bad - good - 1 }, (_, index) => good + 1 + index)
			.filter((index) => !unclear.has(index))
			.toSorted((one, other) => Math.abs(one - middle) - Math.abs(other - middle));
		const [next] = open;

		if (next === undefined) {
			return { good, bad };
		}

		const verdict = await judge(next);

		if (verdict === 'passes') {
			good = next;
		} else if (verdict === 'fails') {
			bad = next;
		} else {
			unclear.add(next);
		}
	}

	return undefined;
}
