import type { RunReply, RunRequest } from './run-worker';

import { plutoModule } from './engine';

export const RUN_TIMEOUT_MS = 3000;

export type RunResult = { output?: string; failure?: string; warnings: string[] };

type Waiting = {
	resolve: (result: RunResult | null) => void;
	timeout: ReturnType<typeof setTimeout>;
};

function startWorker(): Worker {
	const worker = new Worker(new URL('./run-worker.ts', import.meta.url), { type: 'module' });

	worker.postMessage(plutoModule);

	return worker;
}

function resultOf(reply: RunReply): RunResult {
	return 'output' in reply
		? { output: reply.output, warnings: reply.warnings }
		: { failure: reply.failure, warnings: reply.warnings };
}

/** Runs plugins in a worker, so a plugin that never returns stops instead of freezing the page. */
export class Runner {
	private worker = startWorker();
	private latest = 0;
	private pending = new Map<number, Waiting>();

	constructor() {
		this.listen();
	}

	run(harness: string, source: string): Promise<RunResult | null> {
		const id = ++this.latest;

		return new Promise((resolve) => {
			const timeout = setTimeout(() => this.timedOut(id), RUN_TIMEOUT_MS);

			this.pending.set(id, { resolve, timeout });
			this.worker.postMessage({ id, harness, source } satisfies RunRequest);
		});
	}

	private listen() {
		this.worker.onmessage = (event: MessageEvent<RunReply>) => {
			const waiting = this.pending.get(event.data.id);

			if (!waiting) {
				return;
			}

			clearTimeout(waiting.timeout);
			this.pending.delete(event.data.id);
			waiting.resolve(event.data.id === this.latest ? resultOf(event.data) : null);
		};
	}

	private timedOut(id: number) {
		this.worker.terminate();
		this.worker = startWorker();
		this.listen();

		const stopped = `The plugin ran for more than ${RUN_TIMEOUT_MS / 1000} s and was stopped; look for a loop or pattern match that never finishes.`;

		for (const [pendingId, waiting] of this.pending) {
			clearTimeout(waiting.timeout);
			waiting.resolve(
				pendingId === id && id === this.latest ? { failure: stopped, warnings: [] } : null,
			);
		}

		this.pending.clear();
	}
}
