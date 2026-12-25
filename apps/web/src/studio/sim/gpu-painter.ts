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
import { createPictureShelf, type PictureShelf } from './picture-shelf';

const ICON_SIZE = 96;
const LAYER_NUMBERS = 6;
const BLURRED = 'blurred:';
const BLURRED_SIDE = 10;
const BLURRED_ZOOM = 16;

/** How far something is scrolled or moved, in points. */
export type Offset = [x: number, y: number];

/** Where a scroller stands: its offset, and how strongly its content is stretched sideways and down. */
export type Place = [x: number, y: number, stretchX: number, stretchY: number];

/** Where a scroller's content is drawn, and the part of the screen it shows in. */
export type Layer = { shift: Offset; clip: PhoenixFrame };

type Painted = {
	paint: () => void;
	copy: (photo: HTMLCanvasElement, left: number, top: number) => boolean;
};

type Opened = { gpu: Gpu; shelf: PictureShelf; moving: Map<string, MovingPicture> };

export type GpuPainter = {
	load: (
		drawing: Drawing,
		size: [width: number, height: number],
		places: Place[],
		hidden: string[],
	) => void;
	scroll: (places: Place[]) => void;
	layers: () => Layer[];
	rest: (resting: boolean) => void;
	destroy: () => void;
};

const painters = new WeakMap<HTMLCanvasElement, Painted>();
const reloads = new Set<() => void>();
const repaints = new Set<() => void>();
let shared: Promise<Opened | undefined> | undefined;

function reloadAll() {
	reloads.forEach((reload) => reload());
}

function repaintAll() {
	repaints.forEach((repaint) => repaint());
}

onMediaBack(() => {
	void shared?.then((opened) => opened?.shelf.forgive()).then(reloadAll);
});

function addressIn(source: string): string {
	return source.startsWith(BLURRED) ? source.slice(BLURRED.length) : source;
}

function sourceOf(uri: string): string {
	if (uri.startsWith(BLURRED)) {
		return BLURRED + sourceOf(uri.slice(BLURRED.length));
	}

	return pictureSource({ kind: 'image', props: { uri }, children: [] });
}

async function outOfFocus(sharp: ImageBitmap): Promise<ImageBitmap> {
	const scale = BLURRED_SIDE / Math.max(sharp.width, sharp.height);
	const sides = [sharp.width, sharp.height].map((side) => Math.max(1, Math.round(side * scale)));
	const small = await createImageBitmap(sharp, {
		resizeWidth: sides[0],
		resizeHeight: sides[1],
		resizeQuality: 'high',
	});

	return createImageBitmap(small, {
		resizeWidth: sides[0]! * BLURRED_ZOOM,
		resizeHeight: sides[1]! * BLURRED_ZOOM,
		resizeQuality: 'high',
	});
}

async function decode(source: string): Promise<ImageBitmap> {
	if (source.startsWith(BLURRED)) {
		return outOfFocus(await decode(addressIn(source)));
	}

	const image = new Image();
	image.crossOrigin = 'anonymous';
	image.src = readableFrom(source);
	await image.decode();

	const width = image.naturalWidth || ICON_SIZE;
	const height = image.naturalHeight || ICON_SIZE;

	return createImageBitmap(image, { resizeWidth: width, resizeHeight: height });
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

async function openGpu(): Promise<Opened | undefined> {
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
		},
	).finally(restoreRequests);

	if (!gpu) {
		return undefined;
	}

	document.fonts.addEventListener('loadingdone', () => {
		gpu.clear_text();
		reloadAll();
	});

	return withPictures(gpu);
}

function withPictures(gpu: Gpu): Opened {
	const moving = new Map<string, MovingPicture>();

	async function animate(source: string) {
		const picture = await openMovingPicture(source, (image) => {
			if (gpu.has_picture(source)) {
				gpu.picture(source, image);
				repaintAll();
			}
		}).catch(() => undefined);

		if (picture && gpu.has_picture(source)) {
			moving.set(source, picture);
			gpu.moves(source);
			repaintAll();
		} else {
			picture?.close();
		}
	}

	async function load(source: string) {
		const bitmap = await decode(source);

		gpu.picture(source, bitmap);
		bitmap.close();

		if (canMove(source) && !source.startsWith(BLURRED)) {
			void animate(source);
		}
	}

	function drop(source: string) {
		moving.get(source)?.close();
		moving.delete(source);
		gpu.forget(source);
	}

	return { gpu, moving, shelf: createPictureShelf({ load, drop, again: reloadAll }) };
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

	const opened = await shared;
	const painter = opened?.gpu.painter(canvas);

	if (!opened || !painter) {
		return undefined;
	}

	const { moving, shelf } = opened;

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
		const [drawing, size, places, hidden] = loaded!;

		return painter!.load(
			JSON.stringify(drawing.shapes),
			JSON.stringify(drawing.scrollers),
			new Float64Array([...size, phoneWindow().devicePixelRatio || 1]),
			new Float32Array(places.flat()),
			hidden,
			screenDirection() === 'rtl',
			packFamily(),
		);
	}

	function reload() {
		if (!loaded) {
			return;
		}

		const missing = untrack(() => inDirection(directionOf(canvas), loadInDirection));

		shelf.show(canvas, painter!.sources());

		for (const source of missing.filter((wanted) => mayLoad(addressIn(wanted)))) {
			void shelf.want(source).then((arrived) => {
				if (arrived) {
					schedule();
					canvas.dispatchEvent(new Event(PICTURE_LOADED, { bubbles: true }));
				}
			});
		}

		cancelFrame(scheduled);
		paint();
	}

	function load(...next: Parameters<GpuPainter['load']>) {
		loaded = next;
		reload();
	}

	function scroll(places: Place[]) {
		if (loaded) {
			loaded[2] = places;
			painter!.scroll(new Float32Array(places.flat()));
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
		shelf.leave(canvas);
		loaded = undefined;
		painter!.free();
	}

	painters.set(canvas, { paint, copy });

	return { load, scroll, layers, rest, destroy };
}
