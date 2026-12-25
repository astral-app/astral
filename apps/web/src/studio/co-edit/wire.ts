type Read = (bytes: Uint8Array<ArrayBuffer>) => void;

/** A data channel to another studio that keeps what arrives until someone reads it. */
export class Wire {
	private waiting: Uint8Array<ArrayBuffer>[] = [];
	private read: Read = (bytes) => this.waiting.push(bytes);

	constructor(readonly channel: RTCDataChannel) {
		channel.binaryType = 'arraybuffer';
		channel.addEventListener('message', (event: MessageEvent<ArrayBuffer>) =>
			this.read(new Uint8Array(event.data)),
		);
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
	 * Waits for one message and keeps the ones after it.
	 * @returns The message. Rejects when the other studio leaves first.
	 */
	next(): Promise<Uint8Array<ArrayBuffer>> {
		const first = this.waiting.shift();

		if (first) {
			return Promise.resolve(first);
		}

		return new Promise((resolve, reject) => {
			this.read = (bytes) => {
				this.read = (later) => this.waiting.push(later);
				resolve(bytes);
			};
			this.channel.addEventListener('close', () =>
				reject(new Error('The other studio left before its addon arrived.')),
			);
		});
	}

	/**
	 * Sends a message while the channel is open.
	 * @param bytes The message.
	 */
	send(bytes: Uint8Array) {
		if (this.channel.readyState === 'open') {
			this.channel.send(new Uint8Array(bytes));
		}
	}
}
