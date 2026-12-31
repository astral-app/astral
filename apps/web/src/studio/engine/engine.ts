import type { JsonObject, JsonValue } from '~/json';

import { compiledEngine } from './compiled-engine';
import { measureInFont } from './phone-ruler';
import { wordsIn } from './phone-words';
import { createPluto, toolText, type Pluto } from './pluto';
import { ReliableEngine } from './reliable';

const { module: engineModule } = await compiledEngine();

function answer(question: JsonValue): JsonValue {
	const asked = question as JsonObject;

	switch (asked.kind) {
		case 'measure_text':
			return measureInFont(String(asked.text), String(asked.font));
		case 'words':
			return wordsIn(String(asked.text));
		default:
			return null;
	}
}

const running = new ReliableEngine(
	(print) => createPluto(engineModule, print, undefined, answer),
	() => undefined,
);

await running.start();

/** The page's engine. A call that crashes it is repeated in a fresh one, and throws an EngineCrash if that crashes too. */
export const engine: Pick<Pluto, 'test' | 'tool' | 'reply'> = {
	test: (harness, source) =>
		running.run(
			'test',
			() => source,
			(pluto) => pluto.test(harness, source),
		),
	tool: (name, input) =>
		running.run(
			name,
			() => toolText(input),
			(pluto) => pluto.tool(name, input),
		),
	reply: (name, input) =>
		running.run(
			name,
			() => input,
			(pluto) => pluto.reply(name, input),
		),
};

/**
 * Tells a fresh engine what the crashed one knew.
 * @param restore Runs each time the engine was replaced.
 * @returns Stops it.
 */
export function onEngineReplaced(restore: () => void): () => void {
	return running.onReplaced(restore);
}
