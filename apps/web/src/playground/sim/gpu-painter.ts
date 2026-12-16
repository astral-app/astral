import type { DrawRun, DrawShape } from '~/playground/engine/preview';

import { lineHeightOf, lineStart, runFont, wrapRuns } from './label-runs';

import { pictureSource } from './phoenix-style';

const SHAPE_FLOATS = 24;
const IMAGE_FLOATS = 12;
const BYTES_PER_FLOAT = 4;
const ICON_SIZE = 96;

const QUAD = `const CORNERS = array<vec2f, 6>(vec2f(0, 0), vec2f(1, 0), vec2f(0, 1), vec2f(0, 1), vec2f(1, 0), vec2f(1, 1));

struct Screen { size: vec2f, scale: f32, pad: f32 };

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
@group(0) @binding(0) var<uniform> screen: Screen;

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
	out.position = clip_of(shape.rect.xy + corner * shape.rect.zw, screen.size);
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
	let inside = clamp(0.5 - distance * screen.scale, 0.0, 1.0);
	let border = in.shape.y;
	let in_border = select(0.0, clamp(0.5 + (distance + border) * screen.scale, 0.0, 1.0), border > 0.0);
	let base = select(in.fill, gradient(in), in.shape.w > 0.5);
	let color = mix(base, in.border_color, in_border * in.border_color.a);
	let alpha = color.a * inside;
	if (alpha <= 0.0) { discard; }
	return vec4f(color.rgb * alpha, alpha);
}
`;

const IMAGE_SHADER = `${QUAD}
@group(0) @binding(0) var<uniform> screen: Screen;
@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var picture_sampler: sampler;

struct Picture {
	@location(0) rect: vec4f,
	@location(1) tint: vec4f,
	@location(2) shape: vec4f,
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
	out.position = clip_of(picture.rect.xy + corner * picture.rect.zw, screen.size);
	out.half = picture.rect.zw * 0.5;
	out.local = (corner - vec2f(0.5)) * picture.rect.zw;
	out.uv = corner;
	out.tint = picture.tint;
	out.shape = picture.shape;
	return out;
}

@fragment fn fragment_main(in: Varying) -> @location(0) vec4f {
	let inside = clamp(0.5 - rounded(in.local, in.half, in.shape.x) * screen.scale, 0.0, 1.0);
	let texel = textureSample(picture, picture_sampler, in.uv);
	let tinted = vec4f(in.tint.rgb * texel.a * in.tint.a, texel.a * in.tint.a);
	let color = select(texel * in.shape.z, tinted, in.shape.y > 0.5) * inside;
	if (color.a <= 0.0) { discard; }
	return color;
}
`;

const LABEL_SHADER = `${QUAD}
@group(0) @binding(0) var labels: texture_2d<f32>;
@group(0) @binding(1) var label_sampler: sampler;

struct Varying { @builtin(position) position: vec4f, @location(0) uv: vec2f };

@vertex fn vertex_main(@builtin(vertex_index) index: u32) -> Varying {
	let corner = CORNERS[index];
	var out: Varying;
	out.position = vec4f(corner * vec2f(2, -2) + vec2f(-1, 1), 0, 1);
	out.uv = corner;
	return out;
}

@fragment fn fragment_main(in: Varying) -> @location(0) vec4f {
	return textureSample(labels, label_sampler, in.uv);
}
`;

export type GpuPainter = { paint: (shapes: DrawShape[], width: number, height: number) => void };

type Bitmap = ImageBitmap | null;

const BLEND: GPUBlendState = {
	color: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' },
	alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' },
};

const bitmaps = new Map<string, Promise<Bitmap>>();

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

function cssColor(color: number[]): string {
	const [red = 0, green = 0, blue = 0, alpha = 1] = color;

	return `rgba(${Math.round(red * 255)}, ${Math.round(green * 255)}, ${Math.round(blue * 255)}, ${alpha})`;
}

function shapeData(shapes: DrawShape[]): Float32Array<ArrayBuffer> {
	const data = new Float32Array(Math.max(shapes.length, 1) * SHAPE_FLOATS);

	shapes.forEach((shape, index) => {
		const gradient = shape.gradient;

		data.set(
			[
				...shape.frame,
				...shape.fill,
				...shape.border_color,
				shape.radius,
				shape.border,
				gradient?.angle ?? 0,
				gradient ? 1 : 0,
				...(gradient?.from ?? [0, 0, 0, 0]),
				...(gradient?.to ?? [0, 0, 0, 0]),
			],
			index * SHAPE_FLOATS,
		);
	});

	return data;
}

function imageData(shapes: DrawShape[]): Float32Array<ArrayBuffer> {
	const data = new Float32Array(Math.max(shapes.length, 1) * IMAGE_FLOATS);

	shapes.forEach((shape, index) => {
		data.set(
			[
				...shape.frame,
				...(shape.tint ?? [0, 0, 0, 0]),
				shape.radius,
				shape.tint ? 1 : 0,
				1,
				0,
			],
			index * IMAGE_FLOATS,
		);
	});

	return data;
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

function drawLabels(
	shapes: DrawShape[],
	width: number,
	height: number,
	scale: number,
): OffscreenCanvas {
	const canvas = new OffscreenCanvas(Math.ceil(width * scale), Math.ceil(height * scale));
	const context = canvas.getContext('2d');

	if (!context) {
		return canvas;
	}

	context.scale(scale, scale);
	context.textBaseline = 'top';

	for (const shape of shapes) {
		const label = shape.label;

		if (!label) {
			continue;
		}

		const [x, y, labelWidth, labelHeight] = shape.frame;
		const lineHeight = lineHeightOf(label);
		const measure = (text: string, run: DrawRun) => {
			context.font = runFont(label, run);

			return context.measureText(text).width;
		};
		const lines = wrapRuns(label, labelWidth, measure);

		context.save();
		context.beginPath();
		context.rect(x, y, labelWidth, labelHeight);
		context.clip();

		if (shape.clip) {
			context.beginPath();
			context.rect(...shape.clip);
			context.clip();
		}

		lines.forEach((line, index) => {
			const top = y + index * lineHeight;
			const left = x + lineStart(label, line, labelWidth);
			const glyphTop = top + Math.max(0, (lineHeight - label.size) / 2);

			for (const piece of line.pieces) {
				if (piece.run.background) {
					context.fillStyle = cssColor(piece.run.background);
					context.fillRect(left + piece.x, top, piece.width, lineHeight);
				}

				context.font = runFont(label, piece.run);
				context.fillStyle = cssColor(piece.run.color ?? label.color);
				context.fillText(piece.text, left + piece.x, glyphTop);
			}
		});
		context.restore();
	}

	return canvas;
}

/**
 * Sets up WebGPU on a canvas to paint Phoenix draw lists: boxes, gradients, pictures and labels.
 * @param canvas The canvas to draw on.
 * @returns The painter, or nothing when the browser has no usable GPU.
 */
export async function createGpuPainter(canvas: HTMLCanvasElement): Promise<GpuPainter | undefined> {
	const adapter = await navigator.gpu?.requestAdapter();
	const device = await adapter?.requestDevice();
	const context = canvas.getContext('webgpu');

	if (!device || !context) {
		return undefined;
	}

	device.addEventListener('uncapturederror', (event) => {
		console.error('Failed to paint the phone with WebGPU:', event.error.message);
	});

	const format = navigator.gpu.getPreferredCanvasFormat();
	context.configure({ device, format, alphaMode: 'premultiplied' });

	function pipeline(code: string, buffers: GPUVertexBufferLayout[]): GPURenderPipeline {
		const module = device!.createShaderModule({ code });

		return device!.createRenderPipeline({
			layout: 'auto',
			vertex: { module, entryPoint: 'vertex_main', buffers },
			fragment: { module, entryPoint: 'fragment_main', targets: [{ format, blend: BLEND }] },
		});
	}

	const shapePipeline = pipeline(SHAPE_SHADER, [instanceLayout(SHAPE_FLOATS, 6)]);
	const imagePipeline = pipeline(IMAGE_SHADER, [instanceLayout(IMAGE_FLOATS, 3)]);
	const labelPipeline = pipeline(LABEL_SHADER, []);
	const uniforms = device.createBuffer({
		size: 16,
		usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
	});
	const sampler = device.createSampler({ magFilter: 'linear', minFilter: 'linear' });
	const shapeGroup = device.createBindGroup({
		layout: shapePipeline.getBindGroupLayout(0),
		entries: [{ binding: 0, resource: { buffer: uniforms } }],
	});
	const imageScreenGroup = device.createBindGroup({
		layout: imagePipeline.getBindGroupLayout(0),
		entries: [{ binding: 0, resource: { buffer: uniforms } }],
	});
	const textures = new Map<ImageBitmap, GPUBindGroup>();
	const ready = new Map<string, ImageBitmap>();
	let last: [DrawShape[], number, number] | undefined;

	function texture(source: OffscreenCanvas | ImageBitmap): GPUTexture {
		const created = device!.createTexture({
			size: [source.width, source.height],
			format: 'rgba8unorm',
			usage:
				GPUTextureUsage.TEXTURE_BINDING |
				GPUTextureUsage.COPY_DST |
				GPUTextureUsage.RENDER_ATTACHMENT,
		});
		device!.queue.copyExternalImageToTexture(
			{ source },
			{ texture: created, premultipliedAlpha: true },
			[source.width, source.height],
		);

		return created;
	}

	function pictureGroup(bitmap: ImageBitmap): GPUBindGroup {
		let group = textures.get(bitmap);

		if (!group) {
			group = device!.createBindGroup({
				layout: imagePipeline.getBindGroupLayout(1),
				entries: [
					{ binding: 0, resource: texture(bitmap).createView() },
					{ binding: 1, resource: sampler },
				],
			});
			textures.set(bitmap, group);
		}

		return group;
	}

	function request(shapes: DrawShape[]) {
		for (const shape of shapes) {
			const source = shape.image ? sourceOf(shape.image) : '';

			if (!source || ready.has(source)) {
				continue;
			}

			void bitmapOf(source).then((bitmap) => {
				if (!bitmap || ready.has(source)) {
					return;
				}

				ready.set(source, bitmap);

				if (last) {
					paint(...last);
				}
			});
		}
	}

	function paint(shapes: DrawShape[], width: number, height: number) {
		last = [shapes, width, height];
		request(shapes);

		const scale = window.devicePixelRatio || 1;
		canvas.width = Math.max(1, Math.ceil(width * scale));
		canvas.height = Math.max(1, Math.ceil(height * scale));

		const shapeBuffer = device!.createBuffer({
			size: Math.max(shapes.length, 1) * SHAPE_FLOATS * BYTES_PER_FLOAT,
			usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
		});
		const imageBuffer = device!.createBuffer({
			size: Math.max(shapes.length, 1) * IMAGE_FLOATS * BYTES_PER_FLOAT,
			usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
		});
		device!.queue.writeBuffer(shapeBuffer, 0, shapeData(shapes));
		device!.queue.writeBuffer(imageBuffer, 0, imageData(shapes));
		device!.queue.writeBuffer(uniforms, 0, new Float32Array([width, height, scale, 0]));

		const labels = texture(drawLabels(shapes, width, height, scale));
		const labelGroup = device!.createBindGroup({
			layout: labelPipeline.getBindGroupLayout(0),
			entries: [
				{ binding: 0, resource: labels.createView() },
				{ binding: 1, resource: sampler },
			],
		});

		const encoder = device!.createCommandEncoder();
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

		const fullWidth = canvas.width;
		const fullHeight = canvas.height;

		function scissor(clip: DrawShape['clip']) {
			if (!clip) {
				pass.setScissorRect(0, 0, fullWidth, fullHeight);

				return;
			}

			const left = Math.min(fullWidth, Math.max(0, Math.floor(clip[0] * scale)));
			const top = Math.min(fullHeight, Math.max(0, Math.floor(clip[1] * scale)));
			const right = Math.min(
				fullWidth,
				Math.max(left, Math.ceil((clip[0] + clip[2]) * scale)),
			);
			const bottom = Math.min(
				fullHeight,
				Math.max(top, Math.ceil((clip[1] + clip[3]) * scale)),
			);

			pass.setScissorRect(left, top, right - left, bottom - top);
		}

		shapes.forEach((shape, index) => {
			scissor(shape.clip);
			pass.setPipeline(shapePipeline);
			pass.setBindGroup(0, shapeGroup);
			pass.setVertexBuffer(0, shapeBuffer);
			pass.draw(6, 1, 0, index);

			const bitmap = shape.image ? ready.get(sourceOf(shape.image)) : undefined;

			if (bitmap) {
				pass.setPipeline(imagePipeline);
				pass.setBindGroup(0, imageScreenGroup);
				pass.setBindGroup(1, pictureGroup(bitmap));
				pass.setVertexBuffer(0, imageBuffer);
				pass.draw(6, 1, 0, index);
			}
		});

		scissor(null);
		pass.setPipeline(labelPipeline);
		pass.setBindGroup(0, labelGroup);
		pass.draw(6);
		pass.end();
		device!.queue.submit([encoder.finish()]);
		shapeBuffer.destroy();
		imageBuffer.destroy();
		labels.destroy();
	}

	return { paint };
}
