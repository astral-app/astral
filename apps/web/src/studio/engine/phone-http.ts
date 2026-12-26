import type { JsonObject, JsonValue } from '~/json';
import { sampleFile } from '~/studio/sim/sample-files';
import type { NetworkName } from './network-profiles';
import type { Pluto } from './pluto';
import type { Ended, Leaving, Next, Outgoing } from './rust/phone-requests.gen';

export type HttpOptions = {
	url: string;
	method?: string;
	headers?: Record<string, string>;
	body?: string;
	body_base64?: string;
	timeout_ms?: number;
};

/** Why a request stops when the phone loses its connection. */
export const LOST_CONNECTION = 'lost connection';

/** What a phone says of anything it tries without a connection. */
export const OFFLINE = 'The Internet connection appears to be offline.';
const RELAY_REQUEST = 'x-relay-request';
const RELAY_ANSWER = 'x-relay-answer';

type Received = {
	status: number;
	headers: Record<string, string>;
	relayAnswer: string | null;
	body: Uint8Array;
};

let engine: Pick<Pluto, 'tool'> | undefined;
let network: NetworkName = 'online';
let session: string | null = null;
let tellRelayed: (host: string) => void = () => undefined;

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
export function connectAs(next: NetworkName) {
	network = next;
}

/** @returns Whether the phone has no connection at all. */
export function isOffline(): boolean {
	return network === 'offline';
}

/**
 * Sets the engine whose rules (`crates/phone/src/requests.rs`) decide what happens to every request.
 * @param rules The engine.
 */
export function decideWith(rules: Pick<Pluto, 'tool'>) {
	engine = rules;
}

function rules(): Pick<Pluto, 'tool'> {
	if (!engine) {
		throw new Error('Failed to send a request: the phone has no engine yet.');
	}

	return engine;
}

function wait(ms: number): Promise<void> {
	return ms > 0 ? new Promise((resolve) => setTimeout(resolve, ms)) : Promise.resolve();
}

function leavingOf(options: HttpOptions, held: boolean): Leaving {
	const { url, method, headers, timeout_ms } = options;

	return {
		options: { url, method, headers, timeout_ms },
		network,
		signed_in: session !== null,
		sample: sampleFile(url) !== undefined,
		held,
		roll: Math.random(),
		now_ms: Date.now(),
	};
}

function addressOf(request: Outgoing): string {
	return sampleFile(request.url) ?? request.url;
}

/** The session never enters the engine, whose memory is saved to disk. */
function headersOf(request: Outgoing): [string, string][] {
	return request.relay === null
		? request.headers
		: [
				...request.headers,
				['authorization', `Bearer ${session}`],
				[RELAY_REQUEST, encodeURIComponent(request.relay)],
			];
}

function bodyOf(options: HttpOptions, request: Outgoing): BodyInit | undefined {
	if (!request.sends_body) {
		return undefined;
	}

	return options.body_base64 ? Uint8Array.fromBase64(options.body_base64) : options.body;
}

function failed(leaving: Leaving, request: Outgoing, why: Ended): Next {
	return rules().tool('net_fail', { leaving, relayed: request.relay !== null, why });
}

function arrived(leaving: Leaving, request: Outgoing, received: Received): Next {
	const { status, headers, relayAnswer, body } = received;

	return rules().tool('net_arrive', {
		leaving,
		relayed: request.relay !== null,
		status,
		headers,
		body_base64: body.toBase64(),
		relay_answer: relayAnswer === null ? null : decodeURIComponent(relayAnswer),
	});
}

function finish(next: Extract<Next, { kind: 'answer' }>): JsonValue {
	if (next.first_relayed !== null) {
		tellRelayed(next.first_relayed);
	}

	return next.answer;
}

async function readChunks(response: Response, chunk: (data: string) => void) {
	const reader = response.body?.getReader();

	while (reader) {
		const { done, value } = await reader.read();

		if (done) {
			return;
		}

		chunk(value.toBase64());
	}
}

function passOn(next: Next, body: Uint8Array, chunk: (data: string) => void): Next {
	if (next.kind !== 'answer' || !(next.answer as JsonObject).ok) {
		return next;
	}

	chunk(body.toBase64());

	return { ...next, answer: { ...(next.answer as JsonObject), body: '' } };
}

async function attempt(
	options: HttpOptions,
	leaving: Leaving,
	request: Outgoing,
	signal: AbortSignal,
	chunk?: (data: string) => void,
): Promise<Next> {
	const timeout = AbortSignal.timeout(request.timeout_ms);
	const end = (otherwise: Ended) => {
		if (signal.aborted) {
			return failed(
				leaving,
				request,
				signal.reason === LOST_CONNECTION ? 'lost' : 'cancelled',
			);
		}

		return failed(leaving, request, timeout.aborted ? 'timeout' : otherwise);
	};
	let response: Response;

	try {
		response = await fetch(addressOf(request), {
			method: request.method,
			headers: headersOf(request),
			body: bodyOf(options, request),
			credentials: 'omit',
			signal: chunk ? signal : AbortSignal.any([signal, timeout]),
		});
	} catch {
		return end('refused');
	}

	const { status } = response;
	const headers = Object.fromEntries(response.headers);
	const relayAnswer = response.headers.get(RELAY_ANSWER);

	try {
		if (chunk && response.ok && request.relay === null) {
			await readChunks(response, chunk);

			return arrived(leaving, request, {
				status,
				headers,
				relayAnswer,
				body: new Uint8Array(),
			});
		}

		const body = new Uint8Array(await response.arrayBuffer());
		const next = arrived(leaving, request, { status, headers, relayAnswer, body });

		return chunk ? passOn(next, body, chunk) : next;
	} catch {
		return end('cut');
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
	const leaving = leavingOf(options, false);
	let next = rules().tool('net_leave', leaving);

	await wait(next.after_ms);

	while (next.kind === 'send') {
		next = await attempt(options, leaving, next.request, signal, chunk);
		await wait(next.after_ms);
	}

	return finish(next);
}

function headerOf(line: string): [string, string] {
	const colon = line.indexOf(':');

	return [line.slice(0, colon), line.slice(colon + 1).trim()];
}

function isTimeout(error: unknown): boolean {
	return error instanceof DOMException && error.name === 'TimeoutError';
}

function attemptNow(options: HttpOptions, leaving: Leaving, request: Outgoing): Next {
	const sending = new XMLHttpRequest();

	sending.open(request.method, addressOf(request), false);
	sending.timeout = request.timeout_ms;
	sending.responseType = 'arraybuffer';

	for (const [name, value] of headersOf(request)) {
		sending.setRequestHeader(name, value);
	}

	try {
		sending.send(bodyOf(options, request) as XMLHttpRequestBodyInit | undefined);
	} catch (error) {
		return failed(leaving, request, isTimeout(error) ? 'timeout' : 'refused');
	}

	return arrived(leaving, request, {
		status: sending.status,
		headers: Object.fromEntries(
			sending.getAllResponseHeaders().trim().split(/\r?\n/).map(headerOf),
		),
		relayAnswer: sending.getResponseHeader(RELAY_ANSWER),
		body: new Uint8Array(sending.response as ArrayBuffer),
	});
}

/**
 * Sends a request and waits for its answer, for core's own calls that cannot wait otherwise.
 * @param options What core asked for.
 * @returns The answer.
 */
export function exchangeNow(options: HttpOptions): JsonValue {
	const leaving = leavingOf(options, true);
	let next = rules().tool('net_leave', leaving);

	while (next.kind === 'send') {
		next = attemptNow(options, leaving, next.request);
	}

	return finish(next);
}
