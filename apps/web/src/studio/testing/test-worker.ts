import { createPluto, type Pluto } from '~/studio/engine/pluto';

export type TestJob = { id: number; url: string; program: string; file: string };

export type TestReply = { id: number; text: string; milliseconds: number };

let engine: Promise<Pluto> | undefined;

function started(url: string): Promise<Pluto> {
	engine ??= WebAssembly.compileStreaming(fetch(url)).then((module) =>
		createPluto(module, () => undefined),
	);

	return engine;
}

self.addEventListener('message', (event: MessageEvent<TestJob>) => {
	const job = event.data;

	void started(job.url)
		.then((pluto) => {
			const began = performance.now();
			const text = pluto.test(job.program, job.file);

			self.postMessage({ id: job.id, text, milliseconds: performance.now() - began });
		})
		.catch((error: unknown) => {
			self.postMessage({ id: job.id, text: String(error), milliseconds: 0 });
		});
});
