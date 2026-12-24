import type { JsonObject, JsonValue } from '~/json';
import type { Failure } from './rust/service-api.gen';
import type { Answered, Asked } from './rust/service-relay.gen';
import { sampleFile } from '~/studio/sim/sample-files';
import { NETWORK_PROFILES, type NetworkName, dropped, transferMs } from './network-profiles';

export type HttpOptions = {
	url: string;
	method?: string;
	headers?: Record<string, string>;
	body?: string;
	body_base64?: string;
	timeout_ms?: number;
};

export type PhoneNetwork = NetworkName;

const DEFAULT_TIMEOUT_MS = 15_000;
const BLOCKING_TIMEOUT_MS = 2000;
const SILENT_FOR_MS = 60_000;
const FORBIDDEN = new Set([
	'host',
	'user-agent',
	'content-length',
	'connection',
	'cookie',
	'origin',
	'referer',
]);
/** Why a request stops when the phone loses its connection. */
export const LOST_CONNECTION = 'lost connection';

/** What a phone says of anything it tries without a connection. */
export const OFFLINE = 'The Internet connection appears to be offline.';
const BLOCKED =
	'the browser blocked this request; the server does not allow web pages to read it (CORS). Sign in, and the studio sends it through astral instead';
const TIMED_OUT = 'request failed: timeout';
const UNREACHABLE = 'the server could not be reached';
const CANCELLED = 'request failed: cancelled';
const RELAY = 'https://api.astral.llc/v1/studio/relay';
const RELAY_REQUEST = 'x-relay-request';
const RELAY_ANSWER = 'x-relay-answer';
const ONLY_A_SERVER_SENDS = new Set(['user-agent', 'cookie', 'origin', 'referer']);
const READS = new Set(['GET', 'HEAD']);

type AnswerShaper = (answer: JsonObject) => JsonValue;

let shapeAnswer: AnswerShaper | undefined;

let network: PhoneNetwork = 'online';
let session: string | null = null;
let tellRelayed: (host: string) => void = () => undefined;
const open = new Set<string>();
const closed = new Set<string>();
const told = new Set<string>();

/**
 * Lets requests that browsers block go through astral's service, for a signed-in account.
 * @param token The account's session, or null when signed out.
 * @param listener Hears each host that is reached that way, once.
 */
export function relayAs(token: string | null, listener: (host: string) => void) {
	session = token;
	tellRelayed = listener;
}

/**
 * Sets how good the phone's connection is.
 * @param next The connection.
 */
export function connectAs(next: PhoneNetwork) {
	network = next;
}

/** @returns Whether the phone has no connection at all. */
export function isOffline(): boolean {
	return network === 'offline';
}

function wait(ms: number): Promise<void> {
	return ms > 0 ? new Promise((resolve) => setTimeout(resolve, ms)) : Promise.resolve();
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

function methodOf(options: HttpOptions): string {
	return (options.method ?? 'GET').toUpperCase();
}

function originOf(url: string): string {
	return URL.canParse(url) ? new URL(url).origin : '';
}

function relaysFirst(options: HttpOptions): boolean {
	const origin = originOf(options.url);

	if (!session || !origin.startsWith('https:') || sampleFile(options.url)) {
		return false;
	}

	return (
		closed.has(origin) ||
		Object.keys(options.headers ?? {}).some((name) =>
			ONLY_A_SERVER_SENDS.has(name.toLowerCase()),
		) ||
		(!READS.has(methodOf(options)) && !open.has(origin))
	);
}

function relayHeaders(options: HttpOptions): [string, string][] {
	const { url, headers } = options;
	const asked: Asked = { url, method: methodOf(options), headers: headers ?? {} };

	return [
		['authorization', `Bearer ${session}`],
		['content-type', 'application/octet-stream'],
		[RELAY_REQUEST, encodeURIComponent(JSON.stringify(asked))],
	];
}

function noteRelayed(url: string) {
	const { host } = new URL(url);

	if (!told.has(host)) {
		told.add(host);
		tellRelayed(host);
	}
}

function relayed(
	options: HttpOptions,
	status: number,
	answer: string | null,
	body: Uint8Array,
): JsonValue {
	if (status !== 200 || !answer) {
		const refused = JSON.parse(new TextDecoder().decode(body)) as Partial<Failure>;

		return failure(options.url, refused.message ?? `The relay answered ${status}.`);
	}

	const { url, status: code, headers } = JSON.parse(decodeURIComponent(answer)) as Answered;

	noteRelayed(options.url);

	return result(url, code, headers, body);
}

async function exchangeRelayed(
	options: HttpOptions,
	signal: AbortSignal,
	chunk?: (data: string) => void,
): Promise<JsonValue> {
	const response = await fetch(RELAY, {
		method: 'POST',
		headers: relayHeaders(options),
		body: bodyOf(options),
		credentials: 'omit',
		signal,
	});
	const body = new Uint8Array(await response.arrayBuffer());
	const answer = relayed(options, response.status, response.headers.get(RELAY_ANSWER), body);

	if (chunk && (answer as JsonObject).ok) {
		chunk(base64(body));

		return { ...(answer as JsonObject), body: '' };
	}

	return answer;
}

function bodyOf(options: HttpOptions): BodyInit | undefined {
	if (READS.has(methodOf(options))) {
		return undefined;
	}

	return options.body_base64 ? bytesOf(options.body_base64) : options.body;
}

function shaped(answer: JsonObject): JsonValue {
	if (!shapeAnswer) {
		throw new Error('Failed to shape an answer: the phone has no engine yet.');
	}

	return shapeAnswer(answer);
}

function failure(url: string, error: string): JsonValue {
	return shaped({ url, error });
}

function result(
	url: string,
	status: number,
	headers: Record<string, string>,
	body: Uint8Array,
): JsonValue {
	return shaped({ url, status, headers, body_base64: base64(body), protocol: 'h2' });
}

/**
 * Lets core shape every answer, as the phone's own network code does: the body capped at 1 MiB, binary bodies as base64.
 * @param shaper Turns the raw answer, or a failure's `error`, into the answer core expects.
 */
export function shapeAnswersWith(shaper: AnswerShaper) {
	shapeAnswer = shaper;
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

	const profile = NETWORK_PROFILES[network];

	if (dropped(profile)) {
		await wait(profile.latencyMs);

		return failure(options.url, TIMED_OUT);
	}

	await wait(profile.latencyMs);

	const timeout = AbortSignal.timeout(options.timeout_ms ?? DEFAULT_TIMEOUT_MS);
	const whyStopped = (otherwise: string) => {
		if (signal.reason === LOST_CONNECTION) {
			return OFFLINE;
		}

		return timeout.aborted ? TIMED_OUT : otherwise;
	};
	const stopped = chunk ? signal : AbortSignal.any([signal, timeout]);
	const relay = () =>
		exchangeRelayed(options, stopped, chunk).catch(() =>
			failure(options.url, whyStopped(UNREACHABLE)),
		);

	if (relaysFirst(options)) {
		return relay();
	}

	let response: Response;

	try {
		response = await fetch(sampleFile(options.url) ?? options.url, {
			method: options.method ?? 'GET',
			headers: allowedHeaders(options),
			body: bodyOf(options),
			credentials: 'omit',
			signal: stopped,
		});
	} catch {
		if (stopped.aborted) {
			return failure(options.url, whyStopped(CANCELLED));
		}

		if (session && READS.has(methodOf(options))) {
			closed.add(originOf(options.url));

			return relay();
		}

		return failure(options.url, BLOCKED);
	}

	open.add(originOf(options.url));

	try {
		const headers = Object.fromEntries(response.headers);

		if (chunk && response.ok) {
			await readChunks(response, chunk);

			return { status: response.status, ok: true, url: options.url, headers, body: '' };
		}

		const body = new Uint8Array(await response.arrayBuffer());
		await wait(transferMs(profile, body.byteLength));

		return result(options.url, response.status, headers, body);
	} catch {
		return failure(options.url, whyStopped(UNREACHABLE));
	}
}

const silentUntil = new Map<string, number>();

function headerOf(line: string): [string, string] {
	const colon = line.indexOf(':');

	return [line.slice(0, colon), line.slice(colon + 1).trim()];
}

function isTimeout(error: unknown): boolean {
	return error instanceof DOMException && error.name === 'TimeoutError';
}

function sendNow(
	url: string,
	method: string,
	headers: [string, string][],
	body: BodyInit | undefined,
	timeoutMs = DEFAULT_TIMEOUT_MS,
): XMLHttpRequest {
	const request = new XMLHttpRequest();

	request.open(method, url, false);
	request.timeout = Math.min(timeoutMs, BLOCKING_TIMEOUT_MS);
	request.responseType = 'arraybuffer';

	for (const [name, value] of headers) {
		request.setRequestHeader(name, value);
	}

	request.send(body as XMLHttpRequestBodyInit | undefined);

	return request;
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

	if (dropped(NETWORK_PROFILES[network])) {
		return failure(options.url, TIMED_OUT);
	}

	const origin = originOf(options.url);

	if ((silentUntil.get(origin) ?? 0) > Date.now()) {
		return failure(options.url, TIMED_OUT);
	}

	const gaveUp = () => {
		silentUntil.set(origin, Date.now() + SILENT_FOR_MS);

		return failure(options.url, TIMED_OUT);
	};
	const relay = (): JsonValue => {
		try {
			const request = sendNow(
				RELAY,
				'POST',
				relayHeaders(options),
				bodyOf(options),
				options.timeout_ms,
			);

			return relayed(
				options,
				request.status,
				request.getResponseHeader(RELAY_ANSWER),
				new Uint8Array(request.response as ArrayBuffer),
			);
		} catch (error) {
			return isTimeout(error) ? gaveUp() : failure(options.url, UNREACHABLE);
		}
	};

	if (relaysFirst(options)) {
		return relay();
	}

	let request: XMLHttpRequest;

	try {
		request = sendNow(
			sampleFile(options.url) ?? options.url,
			options.method ?? 'GET',
			allowedHeaders(options),
			bodyOf(options),
			options.timeout_ms,
		);
	} catch (error) {
		if (isTimeout(error)) {
			return gaveUp();
		}

		if (session && READS.has(methodOf(options))) {
			closed.add(originOf(options.url));

			return relay();
		}

		return failure(options.url, BLOCKED);
	}

	open.add(originOf(options.url));

	const headers = Object.fromEntries(
		request.getAllResponseHeaders().trim().split(/\r?\n/).map(headerOf),
	);

	return result(
		options.url,
		request.status,
		headers,
		new Uint8Array(request.response as ArrayBuffer),
	);
}
