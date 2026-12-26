import { Assembler, frames } from '~/studio/phone-channel';

type Read = (bytes: Uint8Array) => void;
type Gone = (left: boolean) => void;

const LEAVING = 0;

/** A data channel to another studio that keeps what arrives until someone reads it. */
export class Wire {
	private waiting: Uint8Array[] = [];
	private read: Read = (bytes) => this.waiting.push(bytes);
	private readonly parts = new Assembler();
	private sent = LEAVING;
	private readonly listeners = new Set<Gone>();
	private ended?: { left: boolean };

	/**
	 * Takes over a data channel.
	 * @param channel The channel.
	 * @param reconnect Makes a new wire to the same studio after this one was lost.
	 */
	constructor(
		readonly channel: RTCDataChannel,
		readonly reconnect?: () => Promise<Wire>,
	) {
		channel.binaryType = 'arraybuffer';
		channel.addEventListener('message', (event: MessageEvent<ArrayBuffer>) => {
			const message = this.parts.push(new Uint8Array(event.data));

			if (message?.id === LEAVING) {
				this.end(true);
			} else if (message) {
				this.read(message.payload);
			}
		});
		channel.addEventListener('close', () => this.end(false));
	}

	private end(left: boolean) {
		if (this.ended) {
			return;
		}

		this.ended = { left };

		for (const listener of this.listeners) {
			listener(left);
		}

		this.listeners.clear();
	}

	/**
	 * Hands over what arrived so far, then everything as it arrives.
	 * @param read Takes each message.
	 */
	onBytes(read: Read) {
		const waiting = this.waiting;

		this.waiting = [];
		this.read = read;

		for (const bytes of waiting) {
			read(bytes);
		}
	}

	/**
	 * Tells once when the other studio can no longer be reached.
	 * @param listener Hears whether it left, rather than got lost.
	 */
	onGone(listener: Gone) {
		if (this.ended) {
			listener(this.ended.left);
		} else {
			this.listeners.add(listener);
		}
	}

	/**
	 * Waits for one message and keeps the ones after it.
	 * @returns The message. Rejects when the other studio leaves first.
	 */
	next(): Promise<Uint8Array> {
		const first = this.waiting.shift();

		if (first) {
			return Promise.resolve(first);
		}

		return new Promise((resolve, reject) => {
			this.read = (bytes) => {
				this.read = (later) => this.waiting.push(later);
				resolve(bytes);
			};
			this.onGone(() => reject(new Error('The other studio left before its addon arrived.')));
		});
	}

	/**
	 * Sends a message of any size while the channel is open.
	 * @param bytes The message.
	 */
	send(bytes: Uint8Array) {
		this.sent += 1;
		this.pass(this.sent, bytes);
	}

	private pass(id: number, bytes: Uint8Array) {
		if (this.channel.readyState !== 'open') {
			return;
		}

		for (const frame of frames(id, bytes)) {
			this.channel.send(frame);
		}
	}

	/** Gives the other studio up as lost. */
	lose() {
		this.end(false);
		this.channel.close();
	}

	/** Tells the other studio that this one leaves, then closes the channel. */
	leave() {
		this.pass(LEAVING, new Uint8Array());
		this.ended ??= { left: true };
		this.listeners.clear();
		this.channel.close();
	}
}
