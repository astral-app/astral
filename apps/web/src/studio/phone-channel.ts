import type { Failure } from './engine/rust/service-api.gen';
import type { Answered, Paired } from './engine/rust/service-signal.gen';

export const SIGNAL = 'https://api.astral.llc/v1/studio/signal';
export const STUN = 'stun:stun.cloudflare.com:3478';
const LABEL = 'astral-dev';
const FRAME_HEADER = 8;
const FRAME_PAYLOAD = 16 * 1024;
const ANSWER_POLL_MS = 1500;
const ANSWER_WAIT_MS = 10 * 60 * 1000;
const GATHER_WAIT_MS = 4000;
const REPLY_WAIT_MS = 30_000;
const NO_CONTENT = 204;

export type Job = {
	method: string;
	route: string;
	query?: Record<string, string>;
	body?: string;
};

/** A phone that answers the studio's requests without `cargo astral dev bridge`. */
export type PhoneLink = {
	readonly open: boolean;
	fetch: (path: string, init?: RequestInit) => Promise<Response>;
};

type Reply = { status: number; body: unknown };

type Waiting = { resolve: (reply: Reply) => void; reject: (error: Error) => void };

/**
 * Splits a message into frames of an id, a part number, a part count and up to 16 KiB.
 * @param id The message's id.
 * @param payload Its bytes.
 * @returns The frames in order.
 */
export function frames(id: number, payload: Uint8Array): Uint8Array<ArrayBuffer>[] {
	const count = Math.max(1, Math.ceil(payload.length / FRAME_PAYLOAD));

	return Array.from({ length: count }, (_, index) => {
		const chunk = payload.subarray(index * FRAME_PAYLOAD, (index + 1) * FRAME_PAYLOAD);
		const frame = new Uint8Array(FRAME_HEADER + chunk.length);
		const view = new DataView(frame.buffer);

		view.setUint32(0, id);
		view.setUint16(4, index);
		view.setUint16(6, count);
		frame.set(chunk, FRAME_HEADER);

		return frame;
	});
}

/** Puts framed messages back together. */
export class Assembler {
	private readonly pending = new Map<number, (Uint8Array | undefined)[]>();

	/**
	 * Takes one frame.
	 * @param frame The frame's bytes.
	 * @returns The message's id and bytes once every part arrived.
	 */
	push(frame: Uint8Array): { id: number; payload: Uint8Array } | undefined {
		if (frame.length < FRAME_HEADER) {
			return undefined;
		}

		const view = new DataView(frame.buffer, frame.byteOffset, frame.byteLength);
		const id = view.getUint32(0);
		const index = view.getUint16(4);
		const count = view.getUint16(6);

		if (index >= count) {
			return undefined;
		}

		const parts = this.pending.get(id) ?? Array.from<Uint8Array | undefined>({ length: count });

		parts[index] = frame.slice(FRAME_HEADER);
		this.pending.set(id, parts);

		if (parts.some((part) => part === undefined)) {
			return undefined;
		}

		this.pending.delete(id);
		const total = parts.reduce((sum, part) => sum + (part?.length ?? 0), 0);
		const payload = new Uint8Array(total);
		let offset = 0;

		for (const part of parts) {
			payload.set(part ?? new Uint8Array(), offset);
			offset += part?.length ?? 0;
		}

		return { id, payload };
	}
}

/**
 * Turns a request the studio makes of `cargo astral dev bridge` into the job the phone runs.
 * @param path The bridge path, such as `/logs?since=4`.
 * @param method The HTTP method.
 * @param body The request body.
 * @returns The job, or undefined for a path the phone has no answer for.
 */
export function jobFor(path: string, method: string, body: string): Job | undefined {
	const url = new URL(path, 'http://bridge');
	const parsed = (): Record<string, unknown> =>
		body ? (JSON.parse(body) as Record<string, unknown>) : {};

	switch (`${method} ${url.pathname}`) {
		case 'POST /push': {
			const { manifest, main, modules = {} } = parsed();

			return {
				method: 'PUT',
				route: '/plugin',
				body: JSON.stringify({ manifest, main, modules, assets: {} }),
			};
		}
		case 'POST /eval': {
			const { plugin, code } = parsed();

			return {
				method: 'POST',
				route: '/eval',
				body: JSON.stringify({ plugin, code, shapes: true }),
			};
		}
		case 'GET /logs':
			return {
				method: 'GET',
				route: '/logs',
				query: { since: url.searchParams.get('since') ?? '0' },
			};
		case 'GET /presses':
			return {
				method: 'POST',
				route: '/presses',
				body: JSON.stringify({ after: Number(url.searchParams.get('after') ?? 0) }),
			};
		case 'POST /at':
		case 'POST /tap': {
			const { x, y } = parsed();

			return { method: 'POST', route: url.pathname, body: JSON.stringify({ x, y }) };
		}
		case 'POST /type': {
			const { text } = parsed();

			return { method: 'POST', route: '/type', body: JSON.stringify({ text }) };
		}
		case 'POST /gateway/record':
			return {
				method: 'POST',
				route: '/gateway/record',
				body: JSON.stringify({ on: parsed().on === true }),
			};
		case 'POST /tree':
			return { method: 'POST', route: '/tree', body: '{}' };
		case 'GET /screenshot':
		case 'GET /status':
			return { method: 'GET', route: url.pathname };
		default:
			return undefined;
	}
}

/**
 * Answers a request the studio makes of the device bridge by running a job on a phone.
 * @param path The bridge path.
 * @param init The request.
 * @param send Runs the job and answers its status and JSON body.
 * @returns A response shaped like the bridge's.
 */
export async function answerFrom(
	path: string,
	init: RequestInit,
	send: (job: Job) => Promise<{ status: number; body: string }>,
): Promise<Response> {
	const body = typeof init.body === 'string' ? init.body : '';
	const job = jobFor(path, init.method ?? 'GET', body);

	if (!job) {
		return new Response(JSON.stringify({ error: `the phone has no ${path}` }), { status: 404 });
	}

	const reply = await send(job);

	return new Response(reply.body, { status: reply.status });
}

/**
 * Waits until a connection has gathered its ICE candidates, or four seconds pass.
 * @param connection The connection.
 */
export async function gathered(connection: RTCPeerConnection) {
	if (connection.iceGatheringState === 'complete') {
		return;
	}

	await new Promise<void>((resolve) => {
		const timer = setTimeout(resolve, GATHER_WAIT_MS);

		connection.addEventListener('icegatheringstatechange', () => {
			if (connection.iceGatheringState === 'complete') {
				clearTimeout(timer);
				resolve();
			}
		});
	});
}

/**
 * Reads astral-api's signalling reply, throwing its message on failure.
 * @template T The reply's shape.
 * @param response The response.
 * @returns The reply.
 */
export async function signalled<T>(response: Response): Promise<T> {
	const reply = (await response.json().catch(() => ({}))) as T & Partial<Failure>;

	if (!response.ok) {
		throw new Error(reply.message ?? response.statusText);
	}

	return reply;
}

/** A WebRTC data channel to a phone, paired through a code the phone's owner types in. */
export class PhoneChannel implements PhoneLink {
	private readonly assembler = new Assembler();
	private readonly waiting = new Map<number, Waiting>();
	private nextId = 1;
	private closedHandlers: (() => void)[] = [];

	private constructor(
		private readonly connection: RTCPeerConnection,
		private readonly channel: RTCDataChannel,
	) {
		channel.binaryType = 'arraybuffer';
		channel.addEventListener('message', (event: MessageEvent<ArrayBuffer>) => {
			const message = this.assembler.push(new Uint8Array(event.data));

			if (message) {
				this.settle(message.id, message.payload);
			}
		});
		channel.addEventListener('close', () => this.fail('The phone disconnected.'));
	}

	/**
	 * Offers a connection through astral-api and waits for a phone to answer with the code.
	 * @param shown Called with the code to show while waiting.
	 * @returns The open channel.
	 */
	static async pair(shown: (code: string) => void): Promise<PhoneChannel> {
		const connection = new RTCPeerConnection({ iceServers: [{ urls: STUN }] });
		const channel = connection.createDataChannel(LABEL, { ordered: true });
		const headers = { 'Content-Type': 'text/plain' };

		await connection.setLocalDescription(await connection.createOffer());
		await gathered(connection);

		const { code, secret } = await signalled<Paired>(
			await fetch(SIGNAL, {
				method: 'POST',
				headers,
				body: JSON.stringify({ offer: JSON.stringify(connection.localDescription) }),
			}),
		);

		shown(code);

		const answer = await PhoneChannel.answer(code, secret);

		await connection.setRemoteDescription(JSON.parse(answer) as RTCSessionDescriptionInit);
		await new Promise<void>((resolve, reject) => {
			channel.addEventListener('open', () => resolve());
			connection.addEventListener('connectionstatechange', () => {
				if (connection.connectionState === 'failed') {
					reject(new Error('The phone could not be reached directly.'));
				}
			});
		});

		return new PhoneChannel(connection, channel);
	}

	private static async answer(code: string, secret: string): Promise<string> {
		const deadline = Date.now() + ANSWER_WAIT_MS;

		while (Date.now() < deadline) {
			const response = await fetch(`${SIGNAL}/${code}/answer?secret=${secret}`);

			if (response.status !== NO_CONTENT) {
				return (await signalled<Answered>(response)).answer;
			}

			await new Promise((resolve) => setTimeout(resolve, ANSWER_POLL_MS));
		}

		throw new Error('No phone answered the code in time.');
	}

	get open(): boolean {
		return this.channel.readyState === 'open';
	}

	/**
	 * Calls a function when the phone goes away.
	 * @param handler The function.
	 */
	onClose(handler: () => void) {
		this.closedHandlers.push(handler);
	}

	/**
	 * Runs one job on the phone.
	 * @param job The job.
	 * @returns Its status and body.
	 */
	request(job: Job): Promise<Reply> {
		const id = this.nextId++;
		const payload = new TextEncoder().encode(JSON.stringify({ id, ...job }));

		return new Promise((resolve, reject) => {
			const timer = setTimeout(() => {
				this.waiting.delete(id);
				reject(new Error('The phone did not answer.'));
			}, REPLY_WAIT_MS);

			this.waiting.set(id, {
				resolve: (reply) => {
					clearTimeout(timer);
					resolve(reply);
				},
				reject: (error) => {
					clearTimeout(timer);
					reject(error);
				},
			});

			for (const frame of frames(id, payload)) {
				this.channel.send(frame);
			}
		});
	}

	/**
	 * Answers a request the studio makes of the device bridge over this channel instead.
	 * @param path The bridge path.
	 * @param init The request.
	 * @returns A response shaped like the bridge's.
	 */
	fetch(path: string, init: RequestInit = {}): Promise<Response> {
		return answerFrom(path, init, async (job) => {
			const reply = await this.request(job);

			return { status: reply.status, body: JSON.stringify(reply.body) };
		});
	}

	/**
	 * Opens another data channel on the same connection.
	 * @param label The channel's label, which tells the phone what it carries.
	 * @returns The channel.
	 */
	openChannel(label: string): RTCDataChannel {
		return this.connection.createDataChannel(label, { ordered: true });
	}

	close() {
		this.channel.close();
		this.connection.close();
	}

	private settle(id: number, payload: Uint8Array) {
		const waiting = this.waiting.get(id);

		if (!waiting) {
			return;
		}

		this.waiting.delete(id);

		try {
			waiting.resolve(JSON.parse(new TextDecoder().decode(payload)) as Reply);
		} catch (error) {
			waiting.reject(error as Error);
		}
	}

	private fail(message: string) {
		for (const waiting of this.waiting.values()) {
			waiting.reject(new Error(message));
		}

		this.waiting.clear();

		for (const handler of this.closedHandlers) {
			handler();
		}
	}
}
