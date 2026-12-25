const MOVING = /\.gif(\?|$)|[?&]animated=true|\/stickers\/\d+\.png|\/animated$/;
const UNREADABLE =
	/^https:\/\/cdn\.discordapp\.com\/(media\/v1\/collectibles-shop|assets\/content)\//;
const CDN = 'https://cdn.discordapp.com/';
const PASSED_ON = 'https://api.astral.llc/v1/studio/picture/';
const SHORTEST_FRAME_MS = 20;
const DEFAULT_FRAME_MS = 100;
const MICROSECONDS = 1000;

/** Shows one picture of an animated image at a time, and says when the next is due, until it is closed. */
export type MovingPicture = { tick: (now: number) => number; close: () => void };

type Show = (image: ImageBitmap) => void;

/**
 * Whether a picture's address says it can move.
 * @param source The picture's URL.
 * @returns True for GIFs, Discord's APNG stickers and for what Discord's CDN is asked to animate.
 */
export function canMove(source: string): boolean {
	return 'ImageDecoder' in globalThis && MOVING.test(source);
}

/**
 * Where a picture can be read from: Discord keeps other sites from reading its shop's, so astral passes those on.
 * @param source The picture's URL.
 * @returns The URL to load.
 */
export function readableFrom(source: string): string {
	return UNREADABLE.test(source) ? source.replace(CDN, PASSED_ON) : source;
}

async function decoderOf(source: string): Promise<ImageDecoder | undefined> {
	const response = await fetch(readableFrom(source));
	const type = response.headers.get('content-type')?.split(';')[0] ?? '';

	if (!response.ok || !(await ImageDecoder.isTypeSupported(type))) {
		return undefined;
	}

	const decoder = new ImageDecoder({ data: await response.arrayBuffer(), type });
	await decoder.tracks.ready;
	await decoder.completed;

	return decoder;
}

/**
 * Opens an animated image to be shown frame by frame, decoding only while it is drawn.
 * @param source The picture's URL.
 * @param show Takes each frame as it is due.
 * @returns The moving picture, or nothing for a still one.
 */
export async function openMovingPicture(
	source: string,
	show: Show,
): Promise<MovingPicture | undefined> {
	const decoder = await decoderOf(source);
	const count = decoder?.tracks.selectedTrack?.frameCount ?? 0;

	if (!decoder || count < 2) {
		decoder?.close();

		return undefined;
	}

	let next = 0;
	let due = 0;
	let busy = false;

	async function advance(now: number) {
		const { image } = await decoder!.decode({ frameIndex: next });
		const length = image.duration ? image.duration / MICROSECONDS : DEFAULT_FRAME_MS;

		const bitmap = await createImageBitmap(image);

		image.close();
		show(bitmap);
		bitmap.close();
		next = (next + 1) % count;
		due = now + Math.max(SHORTEST_FRAME_MS, length);
	}

	function tick(now: number): number {
		if (!busy && now >= due) {
			busy = true;
			advance(now)
				.catch(() => {
					due = Infinity;
				})
				.finally(() => {
					busy = false;
				});
		}

		return due;
	}

	return { tick, close: () => decoder.close() };
}
