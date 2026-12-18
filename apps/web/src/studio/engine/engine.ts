import type { JsonObject, JsonValue } from '~/server/sync';

import wasmUrl from '../../../../../target/studio/pluto.wasm?url';
import { measureInFont } from './phone-ruler';
import { createPluto } from './pluto';

const plutoModule = await WebAssembly.compileStreaming(fetch(wasmUrl));

let printed: string[] = [];

function answer(question: JsonValue): JsonValue {
	const asked = question as JsonObject;

	return asked.kind === 'measure_text'
		? measureInFont(String(asked.text), String(asked.font))
		: null;
}

export const engine = await createPluto(
	plutoModule,
	(line) => printed.push(line),
	undefined,
	answer,
);

/**
 * Takes the lines the engine printed since the last call.
 * @returns The lines.
 */
export function takePrinted(): string[] {
	const lines = printed;

	printed = [];

	return lines;
}
