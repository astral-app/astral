import wasmUrl from "../../../../playground/pluto.wasm?url";
import { createPluto } from "./pluto.ts";

let warningSink: (line: string) => void = () => {};

export function setWarningSink(sink: (line: string) => void) {
	warningSink = sink;
}

export const engine = await createPluto(wasmUrl, (line) => warningSink(line));
