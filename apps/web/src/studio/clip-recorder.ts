import { createSignal } from 'solid-js';

import { clipFinish, clipFrame, clipStart } from './engine/tools';
import { download } from './export';
import { paintNow } from './sim/gpu-painter';

export type ClipFormat = 'video' | 'gif';

const FRAMES_PER_SECOND = 30;
const GIF_FRAMES_PER_SECOND = 10;
const GIF_MAX_WIDTH = 360;
const VIDEO_TYPES = ['video/mp4;codecs=avc1', 'video/mp4', 'video/webm;codecs=vp9', 'video/webm'];

type Recording = { stop: () => Promise<void> };

const [recording, setRecording] = createSignal<ClipFormat | null>(null);
let active: Recording | undefined;

/**
 * Which clip is being recorded, if any.
 * @returns The format being recorded, or null.
 */
export function recordingClip(): ClipFormat | null {
	return recording();
}

function phoneCanvas(): HTMLCanvasElement | undefined {
	return [...document.querySelectorAll<HTMLCanvasElement>('canvas.phoenix-gpu')].find(
		(canvas) => getComputedStyle(canvas).visibility !== 'hidden',
	);
}

function videoType(): string {
	return VIDEO_TYPES.find((type) => MediaRecorder.isTypeSupported(type)) ?? '';
}

function sample(
	source: HTMLCanvasElement,
	context: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D,
	width: number,
	height: number,
) {
	paintNow(source);
	context.drawImage(source, 0, 0, width, height);
}

function recordVideo(source: HTMLCanvasElement, name: string): Recording | undefined {
	const mirror = document.createElement('canvas');
	const context = mirror.getContext('2d');

	if (!context) {
		return undefined;
	}

	mirror.width = source.width;
	mirror.height = source.height;
	sample(source, context, mirror.width, mirror.height);

	const type = videoType();
	const recorder = new MediaRecorder(
		mirror.captureStream(FRAMES_PER_SECOND),
		type ? { mimeType: type } : {},
	);
	const chunks: Blob[] = [];
	const timer = setInterval(
		() => sample(source, context, mirror.width, mirror.height),
		1000 / FRAMES_PER_SECOND,
	);

	recorder.ondataavailable = (event) => chunks.push(event.data);
	recorder.start();

	return {
		stop: () =>
			new Promise((resolve) => {
				clearInterval(timer);
				recorder.onstop = () => {
					const blob = new Blob(chunks, { type: recorder.mimeType });
					const extension = recorder.mimeType.startsWith('video/mp4') ? 'mp4' : 'webm';

					download(blob, `${name}.${extension}`);
					resolve();
				};
				recorder.stop();
			}),
	};
}

function base64Of(bytes: Uint8ClampedArray): string {
	let text = '';

	for (let index = 0; index < bytes.length; index += 0x8000) {
		text += String.fromCharCode(...bytes.subarray(index, index + 0x8000));
	}

	return btoa(text);
}

function bytesOf(base64: string): Uint8Array<ArrayBuffer> {
	return Uint8Array.from(atob(base64), (character) => character.charCodeAt(0));
}

function recordGif(source: HTMLCanvasElement, name: string): Recording | undefined {
	const scale = Math.min(1, GIF_MAX_WIDTH / source.width);
	const width = Math.round(source.width * scale);
	const height = Math.round(source.height * scale);
	const context = new OffscreenCanvas(width, height).getContext('2d', { willReadFrequently: true });
	const delay = 1000 / GIF_FRAMES_PER_SECOND;

	if (!context) {
		return undefined;
	}

	clipStart(width, height);

	const timer = setInterval(() => {
		context.clearRect(0, 0, width, height);
		sample(source, context, width, height);
		clipFrame(base64Of(context.getImageData(0, 0, width, height).data), delay);
	}, delay);

	return {
		stop: async () => {
			clearInterval(timer);
			download(new Blob([bytesOf(clipFinish())], { type: 'image/gif' }), `${name}.gif`);
		},
	};
}

/**
 * Starts recording the simulated phone, drawn by the GPU painter.
 * @param format A video (MP4 where the browser records it, else WebM) or a GIF.
 * @param name The file name without its extension.
 * @returns Whether recording started.
 */
export function startClip(format: ClipFormat, name: string): boolean {
	const canvas = phoneCanvas();

	if (active || !canvas) {
		return false;
	}

	active = format === 'gif' ? recordGif(canvas, name) : recordVideo(canvas, name);

	if (!active) {
		return false;
	}

	setRecording(format);
	return true;
}

/**
 * Stops the clip being recorded and downloads it.
 */
export async function stopClip(): Promise<void> {
	const stopping = active;

	active = undefined;
	setRecording(null);
	await stopping?.stop();
}
