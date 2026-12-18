import { untrack } from 'solid-js';

import type {
	DrawClip,
	DrawCorners,
	DrawShape,
	Drawing,
	PhoenixFrame,
} from '~/studio/engine/preview';

import { createGlyphAtlas, type GlyphAtlas } from './gpu-glyphs';
import { createLabelAtlas, type LabelAtlas } from './gpu-labels';
import { intersect, layerOf, placeLayers, shifted, type Offset } from './gpu-layers';
import { canMove, openMovingPicture, readableFrom, type MovingPicture } from './gpu-pictures';
import { IMAGE_SHADER, SHAPE_SHADER } from './gpu-shaders';
import { pictureSource } from './phoenix-style';
import { directionOf, inDirection } from './direction';
import { createGlassPass, watchGlass } from './liquid-glass';

const SHAPE_FLOATS = 60;
const IMAGE_FLOATS = 36;
const MAX_STOPS = 4;
const FIT = { cover: 0, contain: 1, stretch: 2, label: 3, glyph: 4 };
const NOTHING: PhoenixFrame = [0, 0, -1, -1];
const SQUARE: DrawCorners = [0, 0, 0, 0];
const CLEAR = [0, 0, 0, 0];
const WHOLE: PhoenixFrame = [0, 0, 1, 1];
const BYTES_PER_FLOAT = 4;
const ICON_SIZE = 96;
const LAYER_FLOATS = 16;
const LAYER_STRIDE = 256;
const LAYER_BYTES = LAYER_FLOATS * BYTES_PER_FLOAT;

type Painted = {
	paint: () => void;
	copy: (photo: HTMLCanvasElement, left: number, top: number) => boolean;
};

const painters = new WeakMap<HTMLCanvasElement, Painted>();

export type GpuPainter = {
	load: (drawing: Drawing, width: number, height: number, offsets: Offset[]) => void;
	scroll: (offsets: Offset[]) => void;
	rest: (resting: boolean) => void;
	destroy: () => void;
};

type Bitmap = ImageBitmap | null;

type Step = {
	layer: number;
	bounds: PhoenixFrame;
	first: number;
	count: number;
	picture: string | null;
	group: GPUBindGroup | null;
	box: boolean;
	hole: boolean;
};

type Scene = {
	drawing: Drawing;
	width: number;
	height: number;
	scale: number;
	offsets: Offset[];
	steps: Step[];
	shapes: GPUBuffer;
	images: GPUBuffer;
	layers: GPUBuffer;
	groups: GPUBindGroup[];
	content: GPUBindGroup;
};

type Gpu = {
	device: GPUDevice;
	format: GPUTextureFormat;
	shapePipeline: GPURenderPipeline;
	holePipeline: GPURenderPipeline;
	imagePipeline: GPURenderPipeline;
	layerLayout: GPUBindGroupLayout;
	contentLayout: GPUBindGroupLayout;
	labels: LabelAtlas;
	glyphs: GlyphAtlas;
	pictures: Map<string, GPUBindGroup>;
	moving: Map<string, MovingPicture>;
	groupOf: (texture: GPUTexture) => GPUBindGroup;
	glass?: ReturnType<typeof createGlassPass>;
};

const BLEND: GPUBlendState = {
	color: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' },
	alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' },
};

const CUT_OUT: GPUBlendState = {
	color: { srcFactor: 'zero', dstFactor: 'one-minus-src-alpha' },
	alpha: { srcFactor: 'zero', dstFactor: 'one-minus-src-alpha' },
};

const bitmaps = new Map<string, Promise<Bitmap>>();
const reloads = new Set<() => void>();
const repaints = new Set<() => void>();
let shared: Promise<Gpu | undefined> | undefined;

function cutData(clip: DrawClip | null): number[] {
	return [
		...(clip?.frame ?? NOTHING),
		...(clip?.radii ?? SQUARE),
		...(clip?.hole?.frame ?? NOTHING),
	];
}

function boxData(shape: DrawShape): number[] {
	const stops = shape.gradient?.stops ?? [];
	const slots = Array.from({ length: MAX_STOPS }, (_, index) => stops[index]);

	return [
		...shape.frame,
		...shape.fill,
		...shape.border_color,
		...shape.radii,
		...shape.border_sides.map(Number),
		shape.border,
		shape.gradient?.angle ?? 0,
		stops.length,
		shape.rotation,
		...cutData(shape.clip),
		shape.clip?.hole?.radius ?? 0,
		shape.blur,
		0,
		0,
		...slots.flatMap((stop) => stop?.color ?? CLEAR),
		...slots.map((stop) => stop?.at ?? 1),
	];
}

type Placing = {
	frame: PhoenixFrame;
	uv: PhoenixFrame;
	mode: number;
	tint: number[] | null;
	radii: DrawCorners;
};

function pictureData(shape: DrawShape, { frame, uv, mode, tint, radii }: Placing): number[] {
	return [
		...frame,
		...(tint ?? CLEAR),
		...radii,
		...uv,
		tint ? 1 : 0,
		mode === FIT.label || mode === FIT.glyph ? 1 : shape.opacity,
		mode,
		shape.rotation,
		...cutData(shape.clip),
		shape.clip?.hole?.radius ?? 0,
		0,
		0,
		0,
	];
}

function reachOf({ frame, rotation, blur }: DrawShape): PhoenixFrame {
	const [x, y, width, height] = frame;
	const turned = rotation % 180 === 0 ? 0 : Math.abs(width - height) / 2;
	const extra = blur + turned;

	return [x - extra, y - extra, width + extra * 2, height + extra * 2];
}

function hasBox(shape: DrawShape): boolean {
	return (
		(shape.fill[3] ?? 0) > 0 ||
		(shape.border > 0 && (shape.border_color[3] ?? 0) > 0) ||
		shape.gradient !== null
	);
}

function sourceOf(uri: string): string {
	return pictureSource({ kind: 'image', props: { uri }, children: [] });
}

async function decode(source: string): Promise<Bitmap> {
	const image = new Image();
	image.crossOrigin = 'anonymous';
	image.src = readableFrom(source);
	await image.decode();

	const width = image.naturalWidth || ICON_SIZE;
	const height = image.naturalHeight || ICON_SIZE;

	return createImageBitmap(image, { resizeWidth: width, resizeHeight: height });
}

function bitmapOf(source: string): Promise<Bitmap> {
	let pending = bitmaps.get(source);

	if (!pending) {
		pending = decode(source).catch(() => null);
		bitmaps.set(source, pending);
	}

	return pending;
}

async function createGpu(): Promise<Gpu | undefined> {
	const adapter = await navigator.gpu?.requestAdapter();
	const device = await adapter?.requestDevice();

	if (!device) {
		return undefined;
	}

	device.addEventListener('uncapturederror', (event) => {
		console.error('Failed to paint the phone with WebGPU:', event.error.message);
	});
	void device.lost.then(() => {
		shared = undefined;
	});

	const format = navigator.gpu.getPreferredCanvasFormat();
	const sampler = device.createSampler({ magFilter: 'linear', minFilter: 'linear' });
	const layerLayout = device.createBindGroupLayout({
		entries: [
			{
				binding: 0,
				visibility: GPUShaderStage.VERTEX | GPUShaderStage.FRAGMENT,
				buffer: { type: 'uniform' },
			},
		],
	});
	const contentLayout = device.createBindGroupLayout({
		entries: [0, 1].map((binding) => ({
			binding,
			visibility: GPUShaderStage.VERTEX | GPUShaderStage.FRAGMENT,
			buffer: { type: 'read-only-storage' as const },
		})),
	});
	const pictureLayout = device.createBindGroupLayout({
		entries: [
			{ binding: 0, visibility: GPUShaderStage.FRAGMENT, texture: {} },
			{ binding: 1, visibility: GPUShaderStage.FRAGMENT, sampler: {} },
		],
	});

	function pipeline(
		code: string,
		layouts: GPUBindGroupLayout[],
		blend: GPUBlendState = BLEND,
	): GPURenderPipeline {
		const module = device!.createShaderModule({ code });

		return device!.createRenderPipeline({
			layout: device!.createPipelineLayout({ bindGroupLayouts: layouts }),
			vertex: { module, entryPoint: 'vertex_main' },
			fragment: { module, entryPoint: 'fragment_main', targets: [{ format, blend }] },
		});
	}

	function groupOf(texture: GPUTexture): GPUBindGroup {
		return device!.createBindGroup({
			layout: pictureLayout,
			entries: [
				{ binding: 0, resource: texture.createView() },
				{ binding: 1, resource: sampler },
			],
		});
	}

	device.pushErrorScope('validation');

	const pipelines = {
		shapePipeline: pipeline(SHAPE_SHADER, [layerLayout, contentLayout]),
		holePipeline: pipeline(SHAPE_SHADER, [layerLayout, contentLayout], CUT_OUT),
		imagePipeline: pipeline(IMAGE_SHADER, [layerLayout, contentLayout, pictureLayout]),
	};
	const rejected = await device.popErrorScope();

	if (rejected) {
		console.error('Failed to prepare WebGPU for the phone:', rejected.message);
		device.destroy();

		return undefined;
	}

	const labels = createLabelAtlas(device, groupOf);
	const glyphs = createGlyphAtlas(device, groupOf);
	document.fonts.addEventListener('loadingdone', () => {
		labels.clear();
		glyphs.clear();
		reloads.forEach((reload) => reload());
	});

	return {
		device,
		format,
		...pipelines,
		layerLayout,
		contentLayout,
		labels,
		glyphs,
		pictures: new Map(),
		moving: new Map(),
		groupOf,
	};
}

async function animate(gpu: Gpu, source: string, texture: GPUTexture) {
	function show(image: ImageBitmap) {
		if (image.width === texture.width && image.height === texture.height) {
			gpu.device.queue.copyExternalImageToTexture(
				{ source: image },
				{ texture, premultipliedAlpha: true },
				[texture.width, texture.height],
			);
			repaints.forEach((repaint) => repaint());
		}
	}

	const moving = await openMovingPicture(source, show).catch(() => undefined);

	if (moving) {
		gpu.moving.set(source, moving);
		repaints.forEach((repaint) => repaint());
	}
}

async function loadPicture(gpu: Gpu, source: string) {
	const bitmap = await bitmapOf(source);

	if (!bitmap || gpu.pictures.has(source)) {
		return;
	}

	const size = [bitmap.width, bitmap.height];
	const texture = gpu.device.createTexture({
		size,
		format: 'rgba8unorm',
		usage:
			GPUTextureUsage.TEXTURE_BINDING |
			GPUTextureUsage.COPY_DST |
			GPUTextureUsage.RENDER_ATTACHMENT,
	});
	gpu.device.queue.copyExternalImageToTexture(
		{ source: bitmap },
		{ texture, premultipliedAlpha: true },
		size,
	);
	gpu.pictures.set(source, gpu.groupOf(texture));

	if (canMove(source)) {
		void animate(gpu, source, texture);
	}
}

function stepsOf(gpu: Gpu, shapes: DrawShape[], scale: number) {
	const steps: Step[] = [];
	const boxes: number[] = [];
	const images: number[] = [];

	function add(step: Omit<Step, 'first' | 'count'>, data: number[]) {
		const list = step.box ? boxes : images;
		const first = list.length / (step.box ? SHAPE_FLOATS : IMAGE_FLOATS);
		const last = steps.at(-1);

		list.push(...data);

		const sameBoxes = last?.box && step.box && last.hole === step.hole;
		const sameGlyphs =
			last && !last.box && !step.box && step.group !== null && last.group === step.group;

		if (last && (sameBoxes || sameGlyphs) && last.layer === step.layer) {
			const [x, y, width, height] = last.bounds;
			const left = Math.min(x, step.bounds[0]);
			const top = Math.min(y, step.bounds[1]);

			last.count += 1;
			last.bounds = [
				left,
				top,
				Math.max(x + width, step.bounds[0] + step.bounds[2]) - left,
				Math.max(y + height, step.bounds[1] + step.bounds[3]) - top,
			];

			return;
		}

		steps.push({ ...step, first, count: 1 });
	}

	function addPicture(shape: DrawShape, uri: string, placing: Placing) {
		const picture = sourceOf(uri);

		if (picture) {
			const layer = layerOf(shape.scroller);

			add(
				{ layer, bounds: reachOf(shape), picture, group: null, box: false, hole: false },
				pictureData(shape, placing),
			);
		}
	}

	for (const shape of shapes) {
		const layer = layerOf(shape.scroller);

		if (hasBox(shape)) {
			add(
				{
					layer,
					bounds: reachOf(shape),
					picture: null,
					group: null,
					box: true,
					hole: shape.hole,
				},
				boxData(shape),
			);
		}

		if (shape.image) {
			const { frame, tint, radii, fit } = shape;

			addPicture(shape, shape.image, { frame, uv: WHOLE, mode: FIT[fit], tint, radii });
		}

		const glyphs = shape.label && gpu.glyphs.layout(shape.label, shape.frame);

		if (glyphs) {
			for (const glyph of glyphs) {
				add(
					{
						layer,
						bounds: glyph.frame,
						picture: null,
						group: gpu.glyphs.group,
						box: false,
						hole: false,
					},
					pictureData(shape, {
						frame: glyph.frame,
						uv: glyph.uv,
						mode: FIT.glyph,
						tint: glyph.color,
						radii: SQUARE,
					}),
				);
			}

			continue;
		}

		const label = shape.label && gpu.labels.place(shape.label, shape.frame, scale);

		if (!label) {
			continue;
		}

		const [x, y] = shape.frame;
		const plain = { mode: FIT.label, tint: null, radii: SQUARE };

		add(
			{
				layer,
				bounds: reachOf(shape),
				picture: null,
				group: label.group,
				box: false,
				hole: false,
			},
			pictureData(shape, { ...plain, frame: [x, y, ...label.size], uv: label.uv }),
		);

		for (const { uri, tint, frame } of label.images) {
			addPicture(shape, uri, {
				...plain,
				tint,
				frame: shifted(frame, [x, y]),
				uv: WHOLE,
				mode: FIT.contain,
			});
		}
	}

	return { steps, boxes, images };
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
 * Sets up WebGPU on a canvas to paint Phoenix drawings: boxes, gradients, pictures and labels.
 * A drawing is loaded once; scrolling only moves what is already on the GPU.
 * @param canvas The canvas to draw on.
 * @returns The painter, or nothing when the browser has no usable GPU.
 */
export async function createGpuPainter(canvas: HTMLCanvasElement): Promise<GpuPainter | undefined> {
	shared ??= createGpu();

	const gpu = await shared;
	const context = canvas.getContext('webgpu');

	if (!gpu || !context) {
		return undefined;
	}

	const { device } = gpu;
	const glass = (gpu.glass ??= createGlassPass(device, gpu.format));
	let scene: Scene | undefined;
	let scheduled = 0;
	let resting = false;
	let stale = false;
	let nextFrame: ReturnType<typeof setTimeout> | undefined;

	context.configure({
		device,
		format: gpu.format,
		alphaMode: 'premultiplied',
		usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC,
	});

	function instances(data: number[]): GPUBuffer {
		const floats = new Float32Array(Math.max(data.length, SHAPE_FLOATS));
		floats.set(data);

		const buffer = device.createBuffer({
			size: floats.byteLength,
			usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST,
		});
		device.queue.writeBuffer(buffer, 0, floats);

		return buffer;
	}

	function release() {
		scene?.shapes.destroy();
		scene?.images.destroy();
		scene?.layers.destroy();
		scene = undefined;
	}

	function paint() {
		untrack(() => inDirection(directionOf(canvas), paintInDirection));
	}

	function paintInDirection() {
		scheduled = 0;

		if (!scene) {
			return;
		}

		const { width, height, scale, steps } = scene;
		const layers = placeLayers(scene.drawing.scrollers, scene.offsets, scale);
		const screen: PhoenixFrame = [0, 0, width, height];
		const uniforms = new Float32Array((layers.length * LAYER_STRIDE) / BYTES_PER_FLOAT);

		layers.forEach(({ shift, mask }, index) =>
			uniforms.set(
				[
					width,
					height,
					...shift,
					...(mask?.frame ?? NOTHING),
					...(mask?.radii ?? SQUARE),
					scale,
				],
				(index * LAYER_STRIDE) / BYTES_PER_FLOAT,
			),
		);
		device.queue.writeBuffer(scene.layers, 0, uniforms);

		const encoder = device.createCommandEncoder();
		const texture = context!.getCurrentTexture();
		const pass = encoder.beginRenderPass({
			colorAttachments: [
				{
					view: texture.createView(),
					loadOp: 'clear',
					storeOp: 'store',
					clearValue: [0, 0, 0, 0],
				},
			],
		});
		const scissors = layers.map(({ clip }) => {
			const [x, y, clipWidth, clipHeight] = intersect(screen, clip ?? screen);
			const left = Math.min(canvas.width, Math.floor(x * scale));
			const top = Math.min(canvas.height, Math.floor(y * scale));

			return [
				left,
				top,
				Math.min(canvas.width, Math.ceil((x + clipWidth) * scale)) - left,
				Math.min(canvas.height, Math.ceil((y + clipHeight) * scale)) - top,
			] as const;
		});
		const now = performance.now();
		let due = Infinity;
		let layer = -1;
		let pipeline: GPURenderPipeline | undefined;

		pass.setBindGroup(1, scene.content);

		for (const step of steps) {
			const group = step.picture ? gpu!.pictures.get(step.picture) : step.group;
			const placed = layers[step.layer];
			const scissor = scissors[step.layer];

			if (!placed || !scissor || (!step.box && !group)) {
				continue;
			}

			const seen = intersect(placed.clip ?? screen, shifted(step.bounds, placed.shift));

			if (seen[2] <= 0 || seen[3] <= 0 || scissor[2] <= 0 || scissor[3] <= 0) {
				continue;
			}

			const moving = step.picture ? gpu!.moving.get(step.picture) : undefined;

			if (moving) {
				due = Math.min(due, moving.tick(now));
			}

			const wanted = step.hole ? gpu!.holePipeline : gpu!.shapePipeline;
			const next = step.box ? wanted : gpu!.imagePipeline;

			if (pipeline !== next) {
				pipeline = next;
				pass.setPipeline(next);
			}

			if (layer !== step.layer) {
				layer = step.layer;
				pass.setBindGroup(0, scene.groups[layer]!);
				pass.setScissorRect(...scissor);
			}

			if (group) {
				pass.setBindGroup(2, group);
			}

			pass.draw(6, step.count, 0, step.first);
		}

		pass.end();
		glass.draw(encoder, texture, canvas);
		device.queue.submit([encoder.finish()]);
		clearTimeout(nextFrame);

		if (!resting && due > now && due < Infinity) {
			nextFrame = setTimeout(schedule, due - now);
		}
	}

	function copy(photo: HTMLCanvasElement, left: number, top: number): boolean {
		const target = scene && photo.getContext('webgpu');

		if (!target) {
			return false;
		}

		target.configure({
			device,
			format: gpu!.format,
			alphaMode: 'premultiplied',
			usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_DST,
		});
		paint();

		const from: [number, number] = [Math.max(0, left), Math.max(0, top)];
		const to: [number, number] = [from[0] - left, from[1] - top];
		const width = Math.min(canvas.width - from[0], photo.width - to[0]);
		const height = Math.min(canvas.height - from[1], photo.height - to[1]);

		if (width > 0 && height > 0) {
			const encoder = device.createCommandEncoder();

			encoder.copyTextureToTexture(
				{ texture: context!.getCurrentTexture(), origin: from },
				{ texture: target.getCurrentTexture(), origin: to },
				[width, height],
			);
			device.queue.submit([encoder.finish()]);
		}

		return true;
	}

	function schedule() {
		if (resting) {
			stale = true;
		} else {
			scheduled ||= requestAnimationFrame(paint);
		}
	}

	function rest(next: boolean) {
		resting = next;

		if (resting) {
			clearTimeout(nextFrame);
			stale = true;
		} else if (stale) {
			stale = false;
			schedule();
		}
	}

	function load(drawing: Drawing, width: number, height: number, offsets: Offset[]) {
		const scale = window.devicePixelRatio || 1;
		const pixelWidth = Math.max(1, Math.ceil(width * scale));
		const pixelHeight = Math.max(1, Math.ceil(height * scale));

		if (canvas.width !== pixelWidth || canvas.height !== pixelHeight) {
			canvas.width = pixelWidth;
			canvas.height = pixelHeight;
		}

		gpu!.labels.trim();
		gpu!.glyphs.trim();

		const { steps, boxes, images } = stepsOf(gpu!, drawing.shapes, scale);
		const count = drawing.scrollers.length + 1;
		const layers = device.createBuffer({
			size: count * LAYER_STRIDE,
			usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
		});

		const shapes = instances(boxes);
		const pictures = instances(images);

		gpu!.labels.upload();
		release();
		scene = {
			drawing,
			width,
			height,
			scale,
			offsets,
			steps,
			shapes,
			images: pictures,
			layers,
			content: device.createBindGroup({
				layout: gpu!.contentLayout,
				entries: [shapes, pictures].map((buffer, binding) => ({
					binding,
					resource: { buffer },
				})),
			}),
			groups: Array.from({ length: count }, (_, index) =>
				device.createBindGroup({
					layout: gpu!.layerLayout,
					entries: [
						{
							binding: 0,
							resource: {
								buffer: layers,
								offset: index * LAYER_STRIDE,
								size: LAYER_BYTES,
							},
						},
					],
				}),
			),
		};

		for (const source of new Set(steps.map((step) => step.picture))) {
			if (source && !gpu!.pictures.has(source)) {
				void loadPicture(gpu!, source).then(() => {
					schedule();
					canvas.dispatchEvent(new Event(PICTURE_LOADED, { bubbles: true }));
				});
			}
		}

		cancelAnimationFrame(scheduled);
		paint();
	}

	function scroll(offsets: Offset[]) {
		if (scene) {
			scene.offsets = offsets;
			schedule();
		}
	}

	function reload() {
		if (scene) {
			const { drawing, width, height, offsets } = scene;

			load(drawing, width, height, offsets);
		}
	}

	reloads.add(reload);
	repaints.add(schedule);

	const unwatchGlass = watchGlass(schedule);

	function destroy() {
		unwatchGlass();
		reloads.delete(reload);
		repaints.delete(schedule);
		clearTimeout(nextFrame);
		cancelAnimationFrame(scheduled);
		release();
	}

	painters.set(canvas, { paint, copy });

	return { load, scroll, rest, destroy };
}
