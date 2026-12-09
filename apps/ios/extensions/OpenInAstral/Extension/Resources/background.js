(() => {
  // messages.ts
  async function ask(request) {
    return await browser.runtime.sendMessage({ logic: request });
  }
  var defaultSettings = {
    showBanner: true,
    instantOpen: false,
    urlScheme: "astral",
    enableInvites: true,
    enableUsers: true,
    enableChannels: true,
    enableFavorites: true
  };

  // background.ts
  var SETTINGS_OPERATIONS = new Set(["links", "page"]);
  var encoder = new TextEncoder;
  var decoder = new TextDecoder;
  var logic;
  async function loadLogic() {
    const response = await fetch(browser.runtime.getURL("logic.wasm"));
    const { instance } = await WebAssembly.instantiate(await response.arrayBuffer());
    return instance.exports;
  }
  function call(exports, request) {
    const input = encoder.encode(request);
    const pointer = exports.astral_alloc(input.length);
    new Uint8Array(exports.memory.buffer, pointer, input.length).set(input);
    const packed = exports.astral_handle(pointer, input.length);
    exports.astral_free(pointer, input.length);
    const replyPointer = Number(packed >> 32n);
    const replyLength = Number(packed & 0xffffffffn);
    const reply = decoder.decode(new Uint8Array(exports.memory.buffer, replyPointer, replyLength));
    exports.astral_free(replyPointer, replyLength);
    return JSON.parse(reply);
  }
  async function answer(message) {
    logic ??= loadLogic();
    const exports = await logic;
    const request = { ...message.logic };
    if (SETTINGS_OPERATIONS.has(message.logic.op)) {
      request.settings = await browser.storage.local.get(defaultSettings);
    }
    const reply = call(exports, JSON.stringify(request));
    if ("error" in reply)
      throw new Error(`Failed to answer ${message.logic.op}: ${reply.error}`);
    return reply.ok;
  }
  function isLogicMessage(message) {
    return typeof message === "object" && message !== null && "logic" in message;
  }
  function isStageMessage(message) {
    return typeof message === "object" && message !== null && typeof message.browserLoginStage === "string";
  }
  browser.runtime.onMessage.addListener((message) => {
    if (isLogicMessage(message))
      return answer(message);
    if (isStageMessage(message)) {
      browser.runtime.sendNativeMessage({ browserLoginStage: message.browserLoginStage }).catch(() => {
        return;
      });
    }
    return;
  });
})();
