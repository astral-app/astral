import type { JsonValue } from '~/json';

import { createPluto, type Pluto } from './pluto';
import { brokeEngine, PanicNote } from './reliable';
import type { Tools } from './rust/tools.gen';

export type JobOrder = Tools['run_job']['input'];

export type JobRequest =
	| { kind: 'start'; module: WebAssembly.Module }
	| { kind: 'run'; order: JobOrder };

export type JobReply = { request: number; owner: string } & (
	| { value: JsonValue }
	| { error: string }
);

type Engine = { pluto: Pluto; panic: PanicNote };

let module: WebAssembly.Module | undefined;
let engine: Promise<Engine> | undefined;

async function start(compiled: WebAssembly.Module): Promise<Engine> {
	const panic = new PanicNote();

	return { pluto: await createPluto(compiled, (line) => panic.hear(line)), panic };
}

async function run(order: JobOrder): Promise<JsonValue> {
	if (!module) {
		throw new Error('The job engine has not started.');
	}

	engine ??= start(module);

	const { pluto, panic } = await engine;

	try {
		return pluto.tool('run_job', order);
	} catch (error) {
		if (!brokeEngine(error)) {
			throw error;
		}

		engine = undefined;

		throw new Error(panic.reason(error));
	}
}

self.addEventListener('message', ({ data }: MessageEvent<JobRequest>) => {
	if (data.kind === 'start') {
		module = data.module;

		return;
	}

	const { request, owner } = data.order;

	run(data.order).then(
		(value) => self.postMessage({ request, owner, value } satisfies JobReply),
		(error: Error) =>
			self.postMessage({ request, owner, error: error.message } satisfies JobReply),
	);
});
