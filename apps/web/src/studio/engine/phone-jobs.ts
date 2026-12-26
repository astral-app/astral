import type { JobOrder, JobReply, JobRequest } from './job-worker';

let worker: Worker | undefined;

function start(module: WebAssembly.Module, done: (reply: JobReply) => void): Worker {
	const started = new Worker(new URL('./job-worker.ts', import.meta.url), { type: 'module' });

	started.addEventListener('message', ({ data }: MessageEvent<JobReply>) => done(data));
	started.postMessage({ kind: 'start', module } satisfies JobRequest);

	return started;
}

/**
 * Runs an addon's `astral.worker` job in an engine of its own, so the phone keeps drawing. The first job starts it.
 * @param module The studio's compiled engine.
 * @param order The job.
 * @param done What to tell when a job is over.
 */
export function performJob(
	module: WebAssembly.Module,
	order: JobOrder,
	done: (reply: JobReply) => void,
) {
	worker ??= start(module, done);
	worker.postMessage({ kind: 'run', order } satisfies JobRequest);
}
