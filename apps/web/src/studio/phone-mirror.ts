import { Assembler } from './phone-channel';

export const MIRROR_LABEL = 'astral-mirror';

const KIND_CONFIG = 0;
const KIND_FRAME = 1;
const CONFIG_HEADER = 5;
const FRAME_HEADER = 10;

export type MirrorConfig = {
	codec: string;
	width: number;
	height: number;
	description: Uint8Array<ArrayBuffer>;
};

export type MirrorFrame = { key: boolean; timestamp: number; data: Uint8Array<ArrayBuffer> };

/**
 * Reads one message the phone sends on the mirror channel.
 * @param message The message's bytes.
 * @returns The decoder configuration or the encoded frame it holds.
 */
export function readMirrorMessage(
	message: Uint8Array,
): { config: MirrorConfig } | { frame: MirrorFrame } | undefined {
	const view = new DataView(message.buffer, message.byteOffset, message.byteLength);

	if (message[0] === KIND_CONFIG && message.length > CONFIG_HEADER) {
		const codecLength = message[CONFIG_HEADER] ?? 0;
		const codecEnd = CONFIG_HEADER + 1 + codecLength;

		return {
			config: {
				width: view.getUint16(1),
				height: view.getUint16(3),
				codec: new TextDecoder().decode(message.subarray(CONFIG_HEADER + 1, codecEnd)),
				description: message.slice(codecEnd),
			},
		};
	}

	if (message[0] === KIND_FRAME && message.length > FRAME_HEADER) {
		return {
			frame: {
				key: message[1] === 1,
				timestamp: Number(view.getBigUint64(2)),
				data: message.slice(FRAME_HEADER),
			},
		};
	}

	return undefined;
}

/** Decodes the phone's hardware-encoded screen with WebCodecs and draws it on a canvas. */
export class PhoneMirror {
	private readonly assembler = new Assembler();
	private decoder?: VideoDecoder;
	private waitingForKey = true;

	constructor(
		private readonly channel: RTCDataChannel,
		private readonly canvas: HTMLCanvasElement,
	) {
		channel.binaryType = 'arraybuffer';
		channel.addEventListener('message', (event: MessageEvent<ArrayBuffer>) => {
			const message = this.assembler.push(new Uint8Array(event.data));

			if (message) {
				this.take(message.payload);
			}
		});
	}

	close() {
		this.channel.close();

		if (this.decoder?.state !== 'closed') {
			this.decoder?.close();
		}
	}

	private take(payload: Uint8Array) {
		const read = readMirrorMessage(payload);

		if (!read) {
			return;
		}

		if ('config' in read) {
			this.configure(read.config);

			return;
		}

		if (!this.decoder || this.decoder.state !== 'configured') {
			return;
		}

		if (this.waitingForKey && !read.frame.key) {
			return;
		}

		this.waitingForKey = false;
		this.decoder.decode(
			new EncodedVideoChunk({
				type: read.frame.key ? 'key' : 'delta',
				timestamp: read.frame.timestamp,
				data: read.frame.data,
			}),
		);
	}

	private configure(config: MirrorConfig) {
		if (this.decoder?.state !== 'closed') {
			this.decoder?.close();
		}

		this.canvas.width = config.width;
		this.canvas.height = config.height;
		this.waitingForKey = true;
		this.decoder = new VideoDecoder({
			output: (frame) => this.draw(frame),
			error: () => {
				this.waitingForKey = true;
			},
		});
		this.decoder.configure({
			codec: config.codec,
			description: config.description,
			codedWidth: config.width,
			codedHeight: config.height,
			optimizeForLatency: true,
		});
	}

	private draw(frame: VideoFrame) {
		this.canvas.getContext('2d')?.drawImage(frame, 0, 0, this.canvas.width, this.canvas.height);
		frame.close();
	}
}
