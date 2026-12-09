import { defaultSettings, type LogicMessage, type StageMessage } from './messages';

type LogicExports = {
	memory: WebAssembly.Memory;
	astral_alloc(length: number): number;
	astral_free(pointer: number, length: number): void;
	astral_handle(pointer: number, length: number): bigint;
};

type LogicReply = { ok: unknown } | { error: string };

const SETTINGS_OPERATIONS = new Set(['links', 'page']);
const encoder = new TextEncoder();
const decoder = new TextDecoder();
let logic: Promise<LogicExports> | undefined;

async function loadLogic(): Promise<LogicExports> {
	const response = await fetch(browser.runtime.getURL('logic.wasm'));
	const { instance } = await WebAssembly.instantiate(await response.arrayBuffer());
	return instance.exports as unknown as LogicExports;
}

function call(exports: LogicExports, request: string): LogicReply {
	const input = encoder.encode(request);
	const pointer = exports.astral_alloc(input.length);
	new Uint8Array(exports.memory.buffer, pointer, input.length).set(input);
	const packed = exports.astral_handle(pointer, input.length);
	exports.astral_free(pointer, input.length);
	const replyPointer = Number(packed >> 32n);
	const replyLength = Number(packed & 0xffffffffn);
	const reply = decoder.decode(new Uint8Array(exports.memory.buffer, replyPointer, replyLength));
	exports.astral_free(replyPointer, replyLength);
	return JSON.parse(reply) as LogicReply;
}

async function answer(message: LogicMessage): Promise<unknown> {
	logic ??= loadLogic();
	const exports = await logic;
	const request: Record<string, unknown> = { ...message.logic };
	if (SETTINGS_OPERATIONS.has(message.logic.op)) {
		request.settings = await browser.storage.local.get(defaultSettings);
	}
	const reply = call(exports, JSON.stringify(request));
	if ('error' in reply) throw new Error(`Failed to answer ${message.logic.op}: ${reply.error}`);
	return reply.ok;
}

function isLogicMessage(message: unknown): message is LogicMessage {
	return typeof message === 'object' && message !== null && 'logic' in message;
}

function isStageMessage(message: unknown): message is StageMessage {
	return typeof message === 'object' && message !== null && typeof (message as StageMessage).browserLoginStage === 'string';
}

browser.runtime.onMessage.addListener(message => {
	if (isLogicMessage(message)) return answer(message);
	if (isStageMessage(message)) {
		browser.runtime.sendNativeMessage({ browserLoginStage: message.browserLoginStage }).catch(() => undefined);
	}
	return undefined;
});
