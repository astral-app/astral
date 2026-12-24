import { PictureCutter, type Picture } from './h264';
import { eachChunk, type Dial, type Wire } from './wire';

const RECORD = 'exec:screenrecord --output-format=h264 --bit-rate 8000000 --time-limit 180 -';
const QUIET_MS = 100;
const SHORT_RUN_MS = 2000;
const MOST_SHORT_RUNS = 3;
const MICROSECONDS = 1000;

type Shown = { canvas: HTMLCanvasElement; failed: (message: string) => void };

/** Shows an Android phone's screen, recorded by the phone's own `screenrecord`. */
export class UsbMirror {
	private decoder?: VideoDecoder;
	private codec = '';
	private waitingForKey = true;
	private closed = false;
	private hasDrawn = false;
	private wire?: Wire;

	constructor(
		private readonly dial: Dial,
		private readonly shown: Shown,
	) {
		void this.follow();
	}

	/**
	 * Whether a picture has arrived, so a point on the canvas is a point on the phone.
	 * @returns Whether the canvas shows the phone.
	 */
	get isShowing(): boolean {
		return this.hasDrawn;
	}

	/** Stops the recording. */
	close() {
		this.closed = true;
		void this.wire?.close();

		if (this.decoder && this.decoder.state !== 'closed') {
			this.decoder.close();
		}
	}

	private async follow() {
		let shortRuns = 0;

		while (!this.closed && shortRuns < MOST_SHORT_RUNS) {
			const began = performance.now();

			await this.record().catch(() => undefined);
			shortRuns = performance.now() - began < SHORT_RUN_MS ? shortRuns + 1 : 0;
		}

		if (!this.closed) {
			this.shown.failed('The phone stopped sending its screen.');
		}
	}

	private async record() {
		const cutter = new PictureCutter();
		let quiet: ReturnType<typeof setTimeout> | undefined;

		this.wire = await this.dial(RECORD);
		this.waitingForKey = true;

		await eachChunk(this.wire.readable, (chunk) => {
			clearTimeout(quiet);
			cutter.push(chunk).forEach((picture) => this.decode(picture));
			quiet = setTimeout(
				() => cutter.flush().forEach((picture) => this.decode(picture)),
				QUIET_MS,
			);
		});
		clearTimeout(quiet);
	}

	private decode(picture: Picture) {
		if (this.closed) {
			return;
		}

		if (picture.codec && (picture.codec !== this.codec || this.waitingForKey)) {
			this.configure(picture.codec);
		}

		if (this.decoder?.state !== 'configured' || (this.waitingForKey && !picture.key)) {
			return;
		}

		this.waitingForKey = false;
		this.decoder.decode(
			new EncodedVideoChunk({
				type: picture.key ? 'key' : 'delta',
				timestamp: performance.now() * MICROSECONDS,
				data: picture.data,
			}),
		);
	}

	private configure(codec: string) {
		if (this.decoder && this.decoder.state !== 'closed') {
			this.decoder.close();
		}

		this.codec = codec;
		this.decoder = new VideoDecoder({
			output: (frame) => this.draw(frame),
			error: () => void this.wire?.close(),
		});
		this.decoder.configure({ codec, optimizeForLatency: true });
	}

	private draw(frame: VideoFrame) {
		const { canvas } = this.shown;

		if (canvas.width !== frame.displayWidth || canvas.height !== frame.displayHeight) {
			canvas.width = frame.displayWidth;
			canvas.height = frame.displayHeight;
		}

		canvas.getContext('2d')?.drawImage(frame, 0, 0);
		frame.close();
		this.hasDrawn = true;
	}
}
