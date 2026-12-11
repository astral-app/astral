importScripts('logic.js');
const ready = wasm_bindgen({ module_or_path: 'logic_bg.wasm' });
browser.runtime.onMessage.addListener(message => ready.then(() => wasm_bindgen.on_message(message)));
