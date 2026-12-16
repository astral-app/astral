import type { DrawShape } from '~/playground/engine/preview';

const FLOATS_PER_SHAPE = 16;
const BYTES_PER_FLOAT = 4;
const LABEL_FONT = "'gg sans', 'Noto Sans', sans-serif";

const SHAPE_SHADER = `
struct Screen { size: vec2f, scale: f32, pad: f32 };
@group(0) @binding(0) var<uniform> screen: Screen;

struct Shape {
	@location(0) rect: vec4f,
	@location(1) fill: vec4f,
	@location(2) border_color: vec4f,
	@location(3) shape: vec4f,
};

struct Varying {
	@builtin(position) position: vec4f,
	@location(0) local: vec2f,
	@location(1) half: vec2f,
	@location(2) fill: vec4f,
	@location(3) border_color: vec4f,
	@location(4) shape: vec4f,
};

const CORNERS = array<vec2f, 6>(vec2f(0, 0), vec2f(1, 0), vec2f(0, 1), vec2f(0, 1), vec2f(1, 0), vec2f(1, 1));

@vertex fn vertex_main(@builtin(vertex_index) index: u32, shape: Shape) -> Varying {
	let corner = CORNERS[index];
	let point = shape.rect.xy + corner * shape.rect.zw;
	let clip = point / screen.size * vec2f(2, -2) + vec2f(-1, 1);
	var out: Varying;
	out.position = vec4f(clip, 0, 1);
	out.half = shape.rect.zw * 0.5;
	out.local = (corner - vec2f(0.5)) * shape.rect.zw;
	out.fill = shape.fill;
	out.border_color = shape.border_color;
	out.shape = shape.shape;
	return out;
}

fn rounded(local: vec2f, half: vec2f, radius: f32) -> f32 {
	let r = min(radius, min(half.x, half.y));
	let q = abs(local) - half + vec2f(r);
	return length(max(q, vec2f(0))) + min(max(q.x, q.y), 0) - r;
}

@fragment fn fragment_main(in: Varying) -> @location(0) vec4f {
	let distance = rounded(in.local, in.half, in.shape.x);
	let inside = clamp(0.5 - distance * screen.scale, 0, 1);
	let border = in.shape.y;
	let in_border = select(0.0, clamp(0.5 + (distance + border) * screen.scale, 0, 1), border > 0);
	let color = mix(in.fill, in.border_color, in_border * in.border_color.a);
	let alpha = color.a * inside;
	if (alpha <= 0.0) { discard; }
	return vec4f(color.rgb * alpha, alpha);
}
`;

const LABEL_SHADER = `
@group(0) @binding(0) var labels: texture_2d<f32>;
@group(0) @binding(1) var label_sampler: sampler;

struct Varying { @builtin(position) position: vec4f, @location(0) uv: vec2f };

const CORNERS = array<vec2f, 6>(vec2f(0, 0), vec2f(1, 0), vec2f(0, 1), vec2f(0, 1), vec2f(1, 0), vec2f(1, 1));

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

const BLEND: GPUBlendState = {
	color: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' },
	alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' },
};

function cssColor(color: number[]): string {
	const [red = 0, green = 0, blue = 0, alpha = 1] = color;

	return `rgba(${Math.round(red * 255)}, ${Math.round(green * 255)}, ${Math.round(blue * 255)}, ${alpha})`;
}

function shapeData(shapes: DrawShape[]): Float32Array<ArrayBuffer> {
	const data = new Float32Array(Math.max(shapes.length, 1) * FLOATS_PER_SHAPE);

	shapes.forEach((shape, index) => {
		data.set(
			[
				...shape.frame,
				...shape.fill,
				...shape.border_color,
				shape.radius,
				shape.border,
				0,
				0,
			],
			index * FLOATS_PER_SHAPE,
		);
	});

	return data;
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
		const lines = label.text.split('\n');
		const line = labelHeight / Math.max(lines.length, 1);

		context.save();
		context.beginPath();
		context.rect(x, y, labelWidth, labelHeight);
		context.clip();
		context.font = `${label.weight} ${label.size}px ${LABEL_FONT}`;
		context.fillStyle = cssColor(label.color);
		lines.forEach((text, index) => {
			context.fillText(text, x, y + index * line + Math.max(0, (line - label.size) / 2));
		});
		context.restore();
	}

	return canvas;
}

/**
 * Sets up WebGPU on a canvas to paint Phoenix draw lists: rounded boxes with borders, then labels.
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

	const shapeModule = device.createShaderModule({ code: SHAPE_SHADER });
	const labelModule = device.createShaderModule({ code: LABEL_SHADER });
	const shapePipeline = device.createRenderPipeline({
		layout: 'auto',
		vertex: {
			module: shapeModule,
			entryPoint: 'vertex_main',
			buffers: [
				{
					arrayStride: FLOATS_PER_SHAPE * BYTES_PER_FLOAT,
					stepMode: 'instance',
					attributes: [0, 1, 2, 3].map((location) => ({
						shaderLocation: location,
						offset: location * 4 * BYTES_PER_FLOAT,
						format: 'float32x4' as const,
					})),
				},
			],
		},
		fragment: {
			module: shapeModule,
			entryPoint: 'fragment_main',
			targets: [{ format, blend: BLEND }],
		},
	});
	const labelPipeline = device.createRenderPipeline({
		layout: 'auto',
		vertex: { module: labelModule, entryPoint: 'vertex_main' },
		fragment: {
			module: labelModule,
			entryPoint: 'fragment_main',
			targets: [{ format, blend: BLEND }],
		},
	});
	const uniforms = device.createBuffer({
		size: 16,
		usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
	});
	const sampler = device.createSampler({ magFilter: 'linear', minFilter: 'linear' });
	const shapeGroup = device.createBindGroup({
		layout: shapePipeline.getBindGroupLayout(0),
		entries: [{ binding: 0, resource: { buffer: uniforms } }],
	});

	function paint(shapes: DrawShape[], width: number, height: number) {
		const scale = window.devicePixelRatio || 1;
		canvas.width = Math.max(1, Math.ceil(width * scale));
		canvas.height = Math.max(1, Math.ceil(height * scale));

		const data = shapeData(shapes);
		const instances = device!.createBuffer({
			size: data.byteLength,
			usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
		});
		device!.queue.writeBuffer(instances, 0, data);
		device!.queue.writeBuffer(uniforms, 0, new Float32Array([width, height, scale, 0]));

		const labels = drawLabels(shapes, width, height, scale);
		const texture = device!.createTexture({
			size: [labels.width, labels.height],
			format: 'rgba8unorm',
			usage:
				GPUTextureUsage.TEXTURE_BINDING |
				GPUTextureUsage.COPY_DST |
				GPUTextureUsage.RENDER_ATTACHMENT,
		});
		device!.queue.copyExternalImageToTexture(
			{ source: labels },
			{ texture, premultipliedAlpha: true },
			[labels.width, labels.height],
		);
		const labelGroup = device!.createBindGroup({
			layout: labelPipeline.getBindGroupLayout(0),
			entries: [
				{ binding: 0, resource: texture.createView() },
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
		pass.setPipeline(shapePipeline);
		pass.setBindGroup(0, shapeGroup);
		pass.setVertexBuffer(0, instances);
		pass.draw(6, shapes.length);
		pass.setPipeline(labelPipeline);
		pass.setBindGroup(0, labelGroup);
		pass.draw(6);
		pass.end();
		device!.queue.submit([encoder.finish()]);
		instances.destroy();
	}

	return { paint };
}
