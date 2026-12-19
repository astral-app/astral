const MOST_WORKERS = 4;

/**
 * How many workers a test run gets: one per core, at most four, never more than there are jobs.
 * @param jobs The number of jobs.
 * @param cores The browser's `navigator.hardwareConcurrency`.
 * @returns The worker count, at least one.
 */
export function workerCount(jobs: number, cores = 1): number {
	return Math.max(1, Math.min(jobs, cores, MOST_WORKERS));
}

/**
 * Runs jobs on a fixed number of lanes, each lane taking the next job as soon as its last one ends.
 * @template J The job.
 * @template R Its result.
 * @param jobs The jobs, in the order their results are returned.
 * @param lanes How many jobs run at once.
 * @param run Runs one job on a lane.
 * @param finished Called as each job ends, with its position in `jobs`.
 * @returns The results, in job order.
 */
export async function runOnLanes<J, R>(
	jobs: J[],
	lanes: number,
	run: (job: J, lane: number) => Promise<R>,
	finished: (index: number, result: R) => void = () => undefined,
): Promise<R[]> {
	const results: R[] = new Array<R>(jobs.length);
	let next = 0;

	async function lane(number: number) {
		while (next < jobs.length) {
			const index = next;

			next += 1;
			results[index] = await run(jobs[index] as J, number);
			finished(index, results[index]);
		}
	}

	await Promise.all(Array.from({ length: Math.max(1, lanes) }, (_, number) => lane(number)));

	return results;
}
