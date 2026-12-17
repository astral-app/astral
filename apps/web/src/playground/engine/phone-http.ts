import type { JsonObject, JsonValue } from '~/server/sync';

export type HttpOptions = {
	url: string;
	method?: string;
	headers?: Record<string, string>;
	body?: string;
	body_base64?: string;
	timeout_ms?: number;
};

export type PhoneNetwork = 'online' | 'slow' | 'offline';

const DEFAULT_TIMEOUT_MS = 15_000;
const SLOW_MS = 1500;
const MAX_BYTES = 1 << 20;
const FORBIDDEN = new Set([
	'host',
	'user-agent',
	'content-length',
	'connection',
	'cookie',
	'origin',
	'referer',
]);
const OFFLINE = 'The Internet connection appears to be offline.';
const BLOCKED =
	'the browser blocked this request; the server does not allow web pages to read it (CORS)';

let network: PhoneNetwork = 'online';

/**
 * Sets how good the phone's connection is.
 * @param next The connection.
 */
export function connectAs(next: PhoneNetwork) {
	network = next;
}

function bytesOf(encoded: string): Uint8Array<ArrayBuffer> {
	return Uint8Array.from(atob(encoded), (character) => character.charCodeAt(0));
}

function base64(bytes: Uint8Array): string {
	let binary = '';

	for (const byte of bytes) {
		binary += String.fromCharCode(byte);
	}

	return btoa(binary);
}

function allowedHeaders(options: HttpOptions): [string, string][] {
	return Object.entries(options.headers ?? {}).filter(
		([name, value]) => typeof value === 'string' && !FORBIDDEN.has(name.toLowerCase()),
	);
}

function bodyOf(options: HttpOptions): BodyInit | undefined {
	const method = (options.method ?? 'GET').toUpperCase();

	if (method === 'GET' || method === 'HEAD') {
		return undefined;
	}

	return options.body_base64 ? bytesOf(options.body_base64) : options.body;
}

function failure(url: string, error: string): JsonValue {
	return { status: 0, ok: false, url, headers: {}, body: '', error };
}

function result(
	url: string,
	status: number,
	headers: Record<string, string>,
	body: Uint8Array,
): JsonValue {
	const tooLarge = body.length > MAX_BYTES;
	const ok = status >= 200 && status < 300 && !tooLarge;
	const answer = { status, ok, url, headers, protocol: 'h2' };
	const problem: JsonObject = tooLarge ? { error: 'response body exceeds 1 MiB' } : {};
	const shown = body.subarray(0, MAX_BYTES);

	try {
		return {
			...answer,
			...problem,
			body: new TextDecoder('utf-8', { fatal: true }).decode(shown),
		};
	} catch {
		return { ...answer, ...problem, body: '', body_base64: base64(shown) };
	}
}

async function readChunks(response: Response, chunk: (data: string) => void) {
	const reader = response.body?.getReader();

	while (reader) {
		const { done, value } = await reader.read();

		if (done) {
			return;
		}

		chunk(base64(value));
	}
}

/**
 * Sends an addon's request from the page, as the phone's network would.
 * @param options What the addon asked for.
 * @param signal Stops the request when the addon cancels it.
 * @param chunk Receives each base64 piece of a streamed answer, for streamed requests.
 * @returns The answer in the form core expects.
 */
export async function exchange(
	options: HttpOptions,
	signal: AbortSignal,
	chunk?: (data: string) => void,
): Promise<JsonValue> {
	if (network === 'offline') {
		return failure(options.url, OFFLINE);
	}

	if (network === 'slow') {
		await new Promise((resolve) => setTimeout(resolve, SLOW_MS));
	}

	const timeout = AbortSignal.timeout(options.timeout_ms ?? DEFAULT_TIMEOUT_MS);

	try {
		const response = await fetch(options.url, {
			method: options.method ?? 'GET',
			headers: allowedHeaders(options),
			body: bodyOf(options),
			credentials: 'omit',
			signal: chunk ? signal : AbortSignal.any([signal, timeout]),
		});
		const headers = Object.fromEntries(response.headers);

		if (chunk && response.ok) {
			await readChunks(response, chunk);

			return { status: response.status, ok: true, url: options.url, headers, body: '' };
		}

		return result(
			options.url,
			response.status,
			headers,
			new Uint8Array(await response.arrayBuffer()),
		);
	} catch {
		return failure(options.url, timeout.aborted ? 'request failed: timeout' : BLOCKED);
	}
}

/**
 * Sends a request and waits for its answer, for core's own calls that cannot wait otherwise.
 * @param options What core asked for.
 * @returns The answer.
 */
export function exchangeNow(options: HttpOptions): JsonValue {
	if (network === 'offline') {
		return failure(options.url, OFFLINE);
	}

	const request = new XMLHttpRequest();

	try {
		request.open(options.method ?? 'GET', options.url, false);
		request.responseType = 'arraybuffer';

		for (const [name, value] of allowedHeaders(options)) {
			request.setRequestHeader(name, value);
		}

		request.send(bodyOf(options) as XMLHttpRequestBodyInit | undefined);
	} catch {
		return failure(options.url, BLOCKED);
	}

	const headers = Object.fromEntries(
		request
			.getAllResponseHeaders()
			.trim()
			.split(/\r?\n/)
			.map((line) => line.split(/:\s*/, 2) as [string, string]),
	);

	return result(
		options.url,
		request.status,
		headers,
		new Uint8Array(request.response as ArrayBuffer),
	);
}
