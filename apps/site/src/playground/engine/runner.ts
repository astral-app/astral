import { plutoModule } from "./engine.ts";
import type { RunReply, RunRequest } from "./run-worker.ts";

export const RUN_TIMEOUT_MS = 3000;

export type RunResult = { output?: string; failure?: string; warnings: string[] };

function startWorker(): Worker {
	const worker = new Worker(new URL("./run-worker.ts", import.meta.url), { type: "module" });
	worker.postMessage(plutoModule);
	return worker;
}

export class Runner {
	private worker = startWorker();
	private latest = 0;
	private pending = new Map<number, { resolve: (result: RunResult | null) => void; timeout: ReturnType<typeof setTimeout> }>();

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
			const { id, warnings } = event.data;
			const waiting = this.pending.get(id);
			if (!waiting) return;
			clearTimeout(waiting.timeout);
			this.pending.delete(id);
			if (id !== this.latest) return waiting.resolve(null);
			waiting.resolve("output" in event.data ? { output: event.data.output, warnings } : { failure: event.data.failure, warnings });
		};
	}

	private timedOut(id: number) {
		this.worker.terminate();
		this.worker = startWorker();
		this.listen();
		for (const [pendingId, waiting] of this.pending) {
			clearTimeout(waiting.timeout);
			const stopped = `The plugin ran for more than ${RUN_TIMEOUT_MS / 1000} s and was stopped; look for a loop or pattern match that never finishes.`;
			waiting.resolve(pendingId === id && id === this.latest ? { failure: stopped, warnings: [] } : null);
		}
		this.pending.clear();
	}
}
