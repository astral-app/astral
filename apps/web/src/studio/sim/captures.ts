import type { JsonObject } from '~/json';

const JPEG_QUALITY = 0.85;
const RECORDED_TYPES = ['audio/mp4', 'audio/webm'];

/**
 * Asks the browser for its camera or microphone.
 * @param wanted Which one to open.
 * @returns The open stream, or why there is none.
 */
export async function openStream(
	wanted: MediaStreamConstraints,
): Promise<MediaStream | 'denied' | 'unavailable'> {
	try {
		return await navigator.mediaDevices.getUserMedia(wanted);
	} catch (error) {
		return error instanceof DOMException && error.name === 'NotAllowedError'
			? 'denied'
			: 'unavailable';
	}
}

/**
 * Turns a stream's camera or microphone off.
 * @param stream The stream.
 */
export function closeStream(stream: MediaStream | undefined) {
	stream?.getTracks().forEach((track) => track.stop());
}

/**
 * Fits a picture inside a square without enlarging it.
 * @param width The picture's width.
 * @param height The picture's height.
 * @param side The square's side.
 * @returns The fitted size in whole pixels.
 */
export function fitted(width: number, height: number, side: number): [number, number] {
	const scale = Math.min(1, side / Math.max(width, height));

	return [Math.max(1, Math.round(width * scale)), Math.max(1, Math.round(height * scale))];
}

/**
 * Encodes bytes as base64.
 * @param blob The bytes.
 * @returns The base64 text.
 */
export async function encodedBlob(blob: Blob): Promise<string> {
	let binary = '';

	for (const byte of new Uint8Array(await blob.arrayBuffer())) {
		binary += String.fromCharCode(byte);
	}

	return btoa(binary);
}

/**
 * Takes the frame a video shows as a JPEG.
 * @param video The playing video.
 * @param side The photo's longest side.
 * @returns The answer for the phone.
 */
export async function photoOf(video: HTMLVideoElement, side: number): Promise<JsonObject> {
	const [width, height] = fitted(video.videoWidth, video.videoHeight, side);
	const canvas = new OffscreenCanvas(width, height);

	canvas.getContext('2d')?.drawImage(video, 0, 0, width, height);

	const photo = await canvas.convertToBlob({ type: 'image/jpeg', quality: JPEG_QUALITY });

	return { data: await encodedBlob(photo), format: 'jpg', width, height };
}

export type Recorder = { stop: () => Promise<JsonObject> };

/**
 * Records a microphone stream until it is stopped.
 * @param stream The open microphone.
 * @returns The running recorder; stopping it gives the answer for the phone.
 */
export function recordStream(stream: MediaStream): Recorder {
	const type = RECORDED_TYPES.find((known) => MediaRecorder.isTypeSupported(known));
	const recorder = new MediaRecorder(stream, type ? { mimeType: type } : {});
	const parts: Blob[] = [];
	const started = performance.now();

	recorder.addEventListener('dataavailable', (event) => parts.push(event.data));
	recorder.start();

	return {
		stop: async () => {
			const ended = new Promise((resolve) => {
				recorder.addEventListener('stop', resolve, { once: true });
			});
			const duration = Math.round(performance.now() - started);

			recorder.stop();
			await ended;

			return {
				data: await encodedBlob(new Blob(parts)),
				format: recorder.mimeType.startsWith('audio/mp4') ? 'm4a' : 'webm',
				duration,
			};
		},
	};
}
