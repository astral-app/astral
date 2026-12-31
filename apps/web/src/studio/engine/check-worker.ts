import {
	checkIn,
	marksIn,
	type Checked,
	type CheckingEngine,
	type KnownApi,
	type Marks,
} from './checking';
import type { PluginFiles } from '~/studio/workspace/plugin-files';
import { createPluto } from './pluto';
import { ReliableEngine } from './reliable';
import type { Found as FoundFunction } from './rust/function-finder-search.gen';
import type { RestyleRequest } from './rust/studio-icon-recipe.gen';

export type CheckRequest =
	| { id: number; kind: 'start'; module: WebAssembly.Module }
	| {
			id: number;
			kind: 'check';
			source: string;
			known: KnownApi;
			failure: string | null;
			files: PluginFiles;
	  }
	| { id: number; kind: 'marks'; text: string; files: PluginFiles }
	| { id: number; kind: 'functions'; question: string }
	| { id: number; kind: 'restyle'; request: RestyleRequest };

export type CheckAnswer = Checked | Marks | FoundFunction[] | IconFiles | null;

/** PNG files in Base64, by the name of their icon. */
export type IconFiles = Record<string, string>;

export type CheckReply = { id: number; value: CheckAnswer } | { id: number; error: string };

let printed: string[] = [];
let starting: Promise<CheckingEngine> | undefined;

function takePrinted(): string[] {
	const lines = printed;

	printed = [];

	return lines;
}

async function start(module: WebAssembly.Module): Promise<CheckingEngine> {
	const engine = new ReliableEngine(
		(print) => createPluto(module, print),
		(line) => printed.push(line),
	);

	await engine.start();

	return {
		takePrinted,
		tool: (name, input) =>
			engine.run(
				name,
				() => JSON.stringify(input),
				(pluto) => pluto.tool(name, input),
			),
	};
}

async function answer(request: CheckRequest): Promise<CheckAnswer> {
	if (request.kind === 'start') {
		starting ??= start(request.module);
		await starting;

		return null;
	}

	if (!starting) {
		throw new Error('The checking engine has not started.');
	}

	const engine = await starting;

	switch (request.kind) {
		case 'check':
			return checkIn(engine, request.source, request.known, request.failure, request.files);
		case 'marks':
			return marksIn(engine, request.text, request.files);
		case 'functions':
			return engine.tool('function_by_example', request.question);
		case 'restyle':
			return engine.tool('icons_restyled', request.request);
	}
}

self.addEventListener('message', (event: MessageEvent<CheckRequest>) => {
	const { id } = event.data;

	answer(event.data)
		.then((value) => self.postMessage({ id, value } satisfies CheckReply))
		.catch((error: Error) =>
			self.postMessage({ id, error: error.message } satisfies CheckReply),
		);
});
