import wasmUrl from '../../../../../target/studio/pluto.wasm?url';
import { createPluto } from './pluto';

export const plutoModule = await WebAssembly.compileStreaming(fetch(wasmUrl));

export const engine = await createPluto(plutoModule, () => {});
