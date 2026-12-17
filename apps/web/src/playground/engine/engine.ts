import wasmUrl from '../../../../../target/studio/pluto.wasm?url';
import { createPluto } from './pluto';

const plutoModule = await WebAssembly.compileStreaming(fetch(wasmUrl));

let printed: string[] = [];

export const engine = await createPluto(plutoModule, (line) => printed.push(line));

/**
 * Takes the lines the engine printed since the last call.
 * @returns The lines.
 */
export function takePrinted(): string[] {
	const lines = printed;

	printed = [];

	return lines;
}
