import { createPluto, type Pluto } from './pluto';

export type RunRequest = { id: number; harness: string; source: string };
export type RunReply =
	| { id: number; output: string; warnings: string[] }
	| { id: number; failure: string; warnings: string[] };

let lines: string[] = [];
let pluto: Promise<Pluto> | undefined;

function reply(message: RunReply) {
	postMessage(message);
	lines = [];
}

onmessage = async (event: MessageEvent<WebAssembly.Module | RunRequest>) => {
	if (event.data instanceof WebAssembly.Module) {
		pluto = createPluto(event.data, (line) => lines.push(line));

		return;
	}

	const { id, harness, source } = event.data;

	try {
		const engine = await (pluto as Promise<Pluto>);

		reply({ id, output: engine.run(harness, source), warnings: lines });
	} catch (failure) {
		reply({ id, failure: (failure as Error).message, warnings: lines });
	}
};
