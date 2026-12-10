import wasmUrl from '../../../../../packages/playground/pluto.wasm?url';
import { createPluto } from './pluto';

let warningSink: (line: string) => void = () => {};

/**
 * Routes Pluto's printed warnings to one listener, such as the run that is collecting them.
 * @param sink Receives each line.
 */
export function setWarningSink(sink: (line: string) => void) {
	warningSink = sink;
}

// Loaded once, before the playground's first render: every tool call is synchronous after this.
export const engine = await createPluto(wasmUrl, (line) => warningSink(line));
