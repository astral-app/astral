import { untrack } from 'solid-js';

import type { Drawing, PhoenixFrame } from '~/studio/engine/preview';
import { engine } from '~/studio/engine/engine';
import type { ToolName } from '~/studio/engine/pluto';

import initPainter, { Gpu } from '../../../../../target/studio/painter.js';
import { directionOf, inDirection, screenDirection } from './direction';
import { canMove, openMovingPicture, readableFrom, type MovingPicture } from './gpu-pictures';
import { packFamily } from './label-runs';
import { regionsOver, watchGlass } from './liquid-glass';
import { pictureSource } from './phoenix-style';
import { afterPause, cancelFrame, phoneWindow, requestFrame } from './phone-window';
import { mayLoad, onMediaBack } from './phone-media';

const ICON_SIZE = 96;
const LAYER_NUMBERS = 6;

/** How far something is scrolled or moved, in points. */
export type Offset = [x: number, y: number];

/** Where a scroller's content is drawn, and the part of the screen it shows in. */
export type Layer = { shift: Offset; clip: PhoenixFrame };

type Painted = {
	paint: () => void;
	copy: (photo: HTMLCanvasElement, left: number, top: number) => boolean;
};

export type GpuPainter = {
	load: (
		drawing: Drawing,
		size: [width: number, height: number],
		offsets: Offset[],
		hidden: string[],
	) => void;
	scroll: (offsets: Offset[]) => void;
	layers: () => Layer[];
	rest: (resting: boolean) => void;
	destroy: () => void;
};

const painters = new WeakMap<HTMLCanvasElement, Painted>();
const bitmaps = new Map<string, Promise<ImageBitmap | null>>();
const moving = new Map<string, MovingPicture>();
const reloads = new Set<() => void>();
const repaints = new Set<() => void>();
let shared: Promise<Gpu | undefined> | undefined;

onMediaBack(() => reloads.forEach((reload) => reload()));

function sourceOf(uri: string): string {
	return pictureSource({ kind: 'image', props: { uri }, children: [] });
}

async function decode(source: string): Promise<ImageBitmap> {
	const image = new Image();
	image.crossOrigin = 'anonymous';
	image.src = readableFrom(source);
	await image.decode();

	const width = image.naturalWidth || ICON_SIZE;
	const height = image.naturalHeight || ICON_SIZE;

	return createImageBitmap(image, { resizeWidth: width, resizeHeight: height });
}

function bitmapOf(source: string): Promise<ImageBitmap | null> {
	let pending = bitmaps.get(source);

	if (!pending && !mayLoad(source)) {
		return Promise.resolve(null);
	}

	if (!pending) {
		pending = decode(source).catch(() => null);
		bitmaps.set(source, pending);
	}

	return pending;
}

function dropUnknownLimits() {
	const request = GPUAdapter.prototype.requestDevice;

	GPUAdapter.prototype.requestDevice = function requestDevice(this: GPUAdapter, wanted) {
		const known = Object.entries(wanted?.requiredLimits ?? {}).filter(
			([name]) => name in this.limits,
		);

		return request.call(this, { ...wanted, requiredLimits: Object.fromEntries(known) });
	};

	return () => {
		GPUAdapter.prototype.requestDevice = request;
	};
}

async function openGpu(): Promise<Gpu | undefined> {
	if (!navigator.gpu) {
		return undefined;
	}

	await initPainter();

	const restoreRequests = dropUnknownLimits();

	const gpu = await Gpu.open(
		(name: string, input: string) => engine.reply(name as ToolName, input),
		sourceOf,
		(message: string) => console.error('Failed to paint the phone with WebGPU:', message),
		() => {
			shared = undefined;
			moving.clear();
		},
	).finally(restoreRequests);

	if (gpu) {
		document.fonts.addEventListener('loadingdone', () => {
			gpu.clear_text();
			reloads.forEach((reload) => reload());
		});
	}

	return gpu;
}

async function animate(gpu: Gpu, source: string) {
	const picture = await openMovingPicture(source, (image) => {
		gpu.picture(source, image);
		repaints.forEach((repaint) => repaint());
	}).catch(() => undefined);

	if (picture) {
		moving.set(source, picture);
		gpu.moves(source);
		repaints.forEach((repaint) => repaint());
	}
}

async function loadPicture(gpu: Gpu, source: string) {
	const bitmap = await bitmapOf(source);

	if (!bitmap || gpu.has_picture(source)) {
		return;
	}

	gpu.picture(source, bitmap);

	if (canMove(source) && mayLoad(source)) {
		void animate(gpu, source);
	}
}

/**
 * Paints a canvas right away, so its picture can be copied in the same task.
 * @param canvas A canvas a painter draws on.
 */
export function paintNow(canvas: HTMLCanvasElement) {
	painters.get(canvas)?.paint();
}

/**
 * Paints a canvas and copies a part of it to another one without the picture leaving the GPU.
 * Reading a WebGPU canvas back into a 2D one makes Firefox wait for the GPU.
 * @param canvas A canvas a painter draws on.
 * @param photo The canvas to copy to, already as large as the part.
 * @param left The part's left edge in pixels.
 * @param top The part's top edge in pixels.
 * @returns Whether it was copied; false when no painter draws the canvas or the photo is a 2D canvas.
 */
export function copyPainted(
	canvas: HTMLCanvasElement,
	photo: HTMLCanvasElement,
	left: number,
	top: number,
): boolean {
	return painters.get(canvas)?.copy(photo, left, top) ?? false;
}

/** Bubbles from a canvas when one of its pictures has arrived and can be painted. */
export const PICTURE_LOADED = 'phoenix-picture-loaded';

/**
 * Opens the Rust painter on a canvas to paint Phoenix drawings: boxes, gradients, pictures, labels and glass.
 * A drawing is loaded once; scrolling only moves what is already on the GPU.
 * @param canvas The canvas to draw on.
 * @returns The painter, or nothing when the browser has no usable GPU.
 */
export async function createGpuPainter(canvas: HTMLCanvasElement): Promise<GpuPainter | undefined> {
	shared ??= openGpu().catch((error: unknown) => {
		shared = undefined;

		throw error;
	});

	const gpu = await shared;
	const painter = gpu?.painter(canvas);

	if (!gpu || !painter) {
		return undefined;
	}

	let loaded: Parameters<GpuPainter['load']> | undefined;
	let scheduled = 0;
	let resting = false;
	let stale = false;
	let stopWaiting: (() => void) | undefined;

	function paint() {
		scheduled = 0;

		if (!loaded) {
			return;
		}

		const now = performance.now();
		const shown = painter!.paint(new Float32Array(regionsOver(canvas)));
		const due = Math.min(...shown.map((source) => moving.get(source)?.tick(now) ?? Infinity));

		stopWaiting?.();

		if (!resting && due > now && due < Infinity) {
			stopWaiting = afterPause(schedule, due - now);
		}
	}

	function copy(photo: HTMLCanvasElement, left: number, top: number): boolean {
		paint();

		return loaded !== undefined && painter!.copy(photo, left, top);
	}

	function schedule() {
		if (resting) {
			stale = true;
		} else {
			scheduled ||= requestFrame(paint);
		}
	}

	function rest(next: boolean) {
		resting = next;

		if (resting) {
			stopWaiting?.();
			stale = true;
		} else if (stale) {
			stale = false;
			schedule();
		}
	}

	function loadInDirection() {
		const [drawing, size, offsets, hidden] = loaded!;

		return painter!.load(
			JSON.stringify(drawing.shapes),
			JSON.stringify(drawing.scrollers),
			new Float64Array([...size, phoneWindow().devicePixelRatio || 1]),
			new Float32Array(offsets.flat()),
			hidden,
			screenDirection() === 'rtl',
			packFamily(),
		);
	}

	function reload() {
		if (!loaded) {
			return;
		}

		for (const source of untrack(() => inDirection(directionOf(canvas), loadInDirection))) {
			void loadPicture(gpu!, source).then(() => {
				schedule();
				canvas.dispatchEvent(new Event(PICTURE_LOADED, { bubbles: true }));
			});
		}

		cancelFrame(scheduled);
		paint();
	}

	function load(...next: Parameters<GpuPainter['load']>) {
		loaded = next;
		reload();
	}

	function scroll(offsets: Offset[]) {
		if (loaded) {
			loaded[2] = offsets;
			painter!.scroll(new Float32Array(offsets.flat()));
			schedule();
		}
	}

	function layers(): Layer[] {
		const numbers = loaded ? [...painter!.layers()] : [];

		return Array.from({ length: numbers.length / LAYER_NUMBERS }, (_, index) => {
			const [left = 0, top = 0, x = 0, y = 0, width = 0, height = 0] = numbers.slice(
				index * LAYER_NUMBERS,
			);

			return { shift: [left, top], clip: [x, y, width, height] };
		});
	}

	reloads.add(reload);
	repaints.add(schedule);

	const unwatchGlass = watchGlass(schedule);

	function destroy() {
		unwatchGlass();
		reloads.delete(reload);
		repaints.delete(schedule);
		stopWaiting?.();
		cancelFrame(scheduled);
		painters.delete(canvas);
		loaded = undefined;
		painter!.free();
	}

	painters.set(canvas, { paint, copy });

	return { load, scroll, layers, rest, destroy };
}
