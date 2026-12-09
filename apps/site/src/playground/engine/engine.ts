import wasmUrl from "../../../../../packages/playground/pluto.wasm?url";
import { createPluto } from "./pluto.ts";

export const plutoModule = await WebAssembly.compileStreaming(fetch(wasmUrl));

export const engine = await createPluto(plutoModule, () => {});
