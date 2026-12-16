import type { DrawShape, Drawing, PhoenixFrame } from '~/playground/engine/preview';

import { createLabelAtlas, type LabelAtlas } from './gpu-labels';
import { intersect, layerOf, placeLayers, shifted, type Offset } from './gpu-layers';
import { pictureSource } from './phoenix-style';

const SHAPE_FLOATS = 24;
const IMAGE_FLOATS = 16;
const BYTES_PER_FLOAT = 4;
const ICON_SIZE = 96;
const LAYER_FLOATS = 8;
const LAYER_STRIDE = 256;
const LAYER_BYTES = LAYER_FLOATS * BYTES_PER_FLOAT;

const QUAD = `const CORNERS = array<vec2f, 6>(vec2f(0, 0), vec2f(1, 0), vec2f(0, 1), vec2f(0, 1), vec2f(1, 0), vec2f(1, 1));

struct Layer { size: vec2f, shift: vec2f, scale: f32 };

fn clip_of(point: vec2f, size: vec2f) -> vec4f {
	return vec4f(point / size * vec2f(2, -2) + vec2f(-1, 1), 0, 1);
}

fn rounded(local: vec2f, half: vec2f, radius: f32) -> f32 {
	let r = min(radius, min(half.x, half.y));
	let q = abs(local) - half + vec2f(r);
	return length(max(q, vec2f(0))) + min(max(q.x, q.y), 0) - r;
}
`;

const SHAPE_SHADER = `${QUAD}
@group(0) @binding(0) var<uniform> layer: Layer;

struct Shape {
	@location(0) rect: vec4f,
	@location(1) fill: vec4f,
	@location(2) border_color: vec4f,
	@location(3) shape: vec4f,
	@location(4) start: vec4f,
	@location(5) end: vec4f,
};

struct Varying {
	@builtin(position) position: vec4f,
	@location(0) local: vec2f,
	@location(1) half: vec2f,
	@location(2) fill: vec4f,
	@location(3) border_color: vec4f,
	@location(4) shape: vec4f,
	@location(5) start: vec4f,
	@location(6) end: vec4f,
};

@vertex fn vertex_main(@builtin(vertex_index) index: u32, shape: Shape) -> Varying {
	let corner = CORNERS[index];
	var out: Varying;
	out.position = clip_of(shape.rect.xy + layer.shift + corner * shape.rect.zw, layer.size);
	out.half = shape.rect.zw * 0.5;
	out.local = (corner - vec2f(0.5)) * shape.rect.zw;
	out.fill = shape.fill;
	out.border_color = shape.border_color;
	out.shape = shape.shape;
	out.start = shape.start;
	out.end = shape.end;
	return out;
}

fn gradient(in: Varying) -> vec4f {
	let angle = radians(in.shape.z + 90.0);
	let direction = vec2f(sin(angle), -cos(angle));
	let reach = abs(in.half.x * 2.0 * direction.x) + abs(in.half.y * 2.0 * direction.y);
	let t = clamp(dot(in.local, direction) / max(reach, 0.0001) + 0.5, 0.0, 1.0);
	return mix(in.start, in.end, t);
}

@fragment fn fragment_main(in: Varying) -> @location(0) vec4f {
	let distance = rounded(in.local, in.half, in.shape.x);
	let inside = clamp(0.5 - distance * layer.scale, 0.0, 1.0);
	let border = in.shape.y;
	let in_border = select(0.0, clamp(0.5 + (distance + border) * layer.scale, 0.0, 1.0), border > 0.0);
	let base = select(in.fill, gradient(in), in.shape.w > 0.5);
	let color = mix(base, in.border_color, in_border * in.border_color.a);
	let alpha = color.a * inside;
	if (alpha <= 0.0) { discard; }
	return vec4f(color.rgb * alpha, alpha);
}
`;

const IMAGE_SHADER = `${QUAD}
@group(0) @binding(0) var<uniform> layer: Layer;
@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var picture_sampler: sampler;

struct Picture {
	@location(0) rect: vec4f,
	@location(1) tint: vec4f,
	@location(2) shape: vec4f,
	@location(3) uv: vec4f,
};

struct Varying {
	@builtin(position) position: vec4f,
	@location(0) local: vec2f,
	@location(1) half: vec2f,
	@location(2) uv: vec2f,
	@location(3) tint: vec4f,
	@location(4) shape: vec4f,
};

@vertex fn vertex_main(@builtin(vertex_index) index: u32, picture: Picture) -> Varying {
	let corner = CORNERS[index];
	var out: Varying;
	let snapped = round(picture.rect.xy * layer.scale) / layer.scale;
	let start = select(picture.rect.xy, snapped, picture.shape.w > 0.5) + layer.shift;
	out.position = clip_of(start + corner * picture.rect.zw, layer.size);
	out.half = picture.rect.zw * 0.5;
	out.local = (corner - vec2f(0.5)) * picture.rect.zw;
	out.uv = picture.uv.xy + corner * picture.uv.zw;
	out.tint = picture.tint;
	out.shape = picture.shape;
	return out;
}

@fragment fn fragment_main(in: Varying) -> @location(0) vec4f {
	let inside = clamp(0.5 - rounded(in.local, in.half, in.shape.x) * layer.scale, 0.0, 1.0);
	let texel = textureSample(picture, picture_sampler, in.uv);
	let tinted = vec4f(in.tint.rgb * texel.a * in.tint.a, texel.a * in.tint.a);
	let color = select(texel * in.shape.z, tinted, in.shape.y > 0.5) * inside;
	if (color.a <= 0.0) { discard; }
	return color;
}
`;

export type GpuPainter = {
	load: (drawing: Drawing, width: number, height: number) => void;
	scroll: (offsets: Offset[]) => void;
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
};

type Gpu = {
	device: GPUDevice;
	format: GPUTextureFormat;
	shapePipeline: GPURenderPipeline;
	imagePipeline: GPURenderPipeline;
	layerLayout: GPUBindGroupLayout;
	labels: LabelAtlas;
	pictures: Map<string, GPUBindGroup>;
	groupOf: (texture: GPUTexture) => GPUBindGroup;
};

const BLEND: GPUBlendState = {
	color: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' },
	alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' },
};

const bitmaps = new Map<string, Promise<Bitmap>>();
const reloads = new Set<() => void>();
let shared: Promise<Gpu | undefined> | undefined;

function instanceLayout(floats: number, locations: number): GPUVertexBufferLayout {
	return {
		arrayStride: floats * BYTES_PER_FLOAT,
		stepMode: 'instance',
		attributes: Array.from({ length: locations }, (_, location) => ({
			shaderLocation: location,
			offset: location * 4 * BYTES_PER_FLOAT,
			format: 'float32x4' as const,
		})),
	};
}

function boxData(shape: DrawShape): number[] {
	const gradient = shape.gradient;

	return [
		...shape.frame,
		...shape.fill,
		...shape.border_color,
		shape.radius,
		shape.border,
		gradient?.angle ?? 0,
		gradient ? 1 : 0,
		...(gradient?.from ?? [0, 0, 0, 0]),
		...(gradient?.to ?? [0, 0, 0, 0]),
	];
}

function imageData(shape: DrawShape): number[] {
	return [
		...shape.frame,
		...(shape.tint ?? [0, 0, 0, 0]),
		shape.radius,
		shape.tint ? 1 : 0,
		shape.opacity,
		0,
		0,
		0,
		1,
		1,
	];
}

function labelData(frame: PhoenixFrame, uv: PhoenixFrame): number[] {
	return [...frame, 0, 0, 0, 0, 0, 0, 1, 1, ...uv];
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
	image.src = source;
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
	const pictureLayout = device.createBindGroupLayout({
		entries: [
			{ binding: 0, visibility: GPUShaderStage.FRAGMENT, texture: {} },
			{ binding: 1, visibility: GPUShaderStage.FRAGMENT, sampler: {} },
		],
	});

	function pipeline(
		code: string,
		layouts: GPUBindGroupLayout[],
		buffers: GPUVertexBufferLayout[],
	): GPURenderPipeline {
		const module = device!.createShaderModule({ code });

		return device!.createRenderPipeline({
			layout: device!.createPipelineLayout({ bindGroupLayouts: layouts }),
			vertex: { module, entryPoint: 'vertex_main', buffers },
			fragment: { module, entryPoint: 'fragment_main', targets: [{ format, blend: BLEND }] },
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

	const labels = createLabelAtlas(device, groupOf);
	document.fonts.addEventListener('loadingdone', () => {
		labels.clear();
		reloads.forEach((reload) => reload());
	});

	return {
		device,
		format,
		shapePipeline: pipeline(SHAPE_SHADER, [layerLayout], [instanceLayout(SHAPE_FLOATS, 6)]),
		imagePipeline: pipeline(
			IMAGE_SHADER,
			[layerLayout, pictureLayout],
			[instanceLayout(IMAGE_FLOATS, 4)],
		),
		layerLayout,
		labels,
		pictures: new Map(),
		groupOf,
	};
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

		if (last?.box && step.box && last.layer === step.layer) {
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

	for (const shape of shapes) {
		const layer = layerOf(shape.scroller);
		const bounds = shape.frame;

		if (hasBox(shape)) {
			add({ layer, bounds, picture: null, group: null, box: true }, boxData(shape));
		}

		const picture = shape.image ? sourceOf(shape.image) : '';

		if (picture) {
			add({ layer, bounds, picture, group: null, box: false }, imageData(shape));
		}

		const label = shape.label && gpu.labels.place(shape.label, shape.frame, scale);

		if (label) {
			const frame: PhoenixFrame = [shape.frame[0], shape.frame[1], ...label.size];

			add(
				{ layer, bounds: frame, picture: null, group: label.group, box: false },
				labelData(frame, label.uv),
			);
		}
	}

	return { steps, boxes, images };
}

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
	let scene: Scene | undefined;
	let scheduled = 0;

	context.configure({ device, format: gpu.format, alphaMode: 'premultiplied' });

	function instances(data: number[]): GPUBuffer {
		const floats = new Float32Array(Math.max(data.length, IMAGE_FLOATS));
		floats.set(data);

		const buffer = device.createBuffer({
			size: floats.byteLength,
			usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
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
		scheduled = 0;

		if (!scene) {
			return;
		}

		const { width, height, scale, steps } = scene;
		const layers = placeLayers(scene.drawing.scrollers, scene.offsets, scale);
		const screen: PhoenixFrame = [0, 0, width, height];
		const uniforms = new Float32Array((layers.length * LAYER_STRIDE) / BYTES_PER_FLOAT);

		layers.forEach(({ shift }, index) =>
			uniforms.set(
				[width, height, shift[0], shift[1], scale],
				(index * LAYER_STRIDE) / BYTES_PER_FLOAT,
			),
		);
		device.queue.writeBuffer(scene.layers, 0, uniforms);

		const encoder = device.createCommandEncoder();
		const pass = encoder.beginRenderPass({
			colorAttachments: [
				{
					view: context!.getCurrentTexture().createView(),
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
		let layer = -1;
		let box: boolean | undefined;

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

			if (box !== step.box) {
				box = step.box;
				pass.setPipeline(box ? gpu!.shapePipeline : gpu!.imagePipeline);
				pass.setVertexBuffer(0, box ? scene.shapes : scene.images);
			}

			if (layer !== step.layer) {
				layer = step.layer;
				pass.setBindGroup(0, scene.groups[layer]!);
				pass.setScissorRect(...scissor);
			}

			if (group) {
				pass.setBindGroup(1, group);
			}

			pass.draw(6, step.count, 0, step.first);
		}

		pass.end();
		device.queue.submit([encoder.finish()]);
	}

	function schedule() {
		scheduled ||= requestAnimationFrame(paint);
	}

	function load(drawing: Drawing, width: number, height: number) {
		const scale = window.devicePixelRatio || 1;
		const pixelWidth = Math.max(1, Math.ceil(width * scale));
		const pixelHeight = Math.max(1, Math.ceil(height * scale));

		if (canvas.width !== pixelWidth || canvas.height !== pixelHeight) {
			canvas.width = pixelWidth;
			canvas.height = pixelHeight;
		}

		gpu!.labels.trim();

		const { steps, boxes, images } = stepsOf(gpu!, drawing.shapes, scale);
		const count = drawing.scrollers.length + 1;
		const layers = device.createBuffer({
			size: count * LAYER_STRIDE,
			usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
		});

		gpu!.labels.upload();
		release();
		scene = {
			drawing,
			width,
			height,
			scale,
			offsets: drawing.scrollers.map((scroller) => scroller.offset),
			steps,
			shapes: instances(boxes),
			images: instances(images),
			layers,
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
				void loadPicture(gpu!, source).then(schedule);
			}
		}

		schedule();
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

			load(drawing, width, height);
			scroll(offsets);
		}
	}

	reloads.add(reload);

	function destroy() {
		reloads.delete(reload);
		cancelAnimationFrame(scheduled);
		release();
	}

	return { load, scroll, destroy };
}
