import { onCleanup } from 'solid-js';

const REGION_FLOATS = 12;
const MAX_REGIONS = 16;
const SETTLE_MS = 450;
const BYTES_PER_FLOAT = 4;
const RIM_WIDTH = 18;
const BEND = 14;
const FROST = 10;
const TINT = 0.18;
const PANE_MOTIONS = ['animationstart', 'animationend', 'transitionrun', 'transitionend'];
const TINT_SHADE = 0.12;

/** Bends what the phone painted under a pane of glass: refraction at the rim, a soft blur inside, a lit edge. */
const GLASS_SHADER = `const CORNERS = array<vec2f, 6>(vec2f(0, 0), vec2f(1, 0), vec2f(0, 1), vec2f(0, 1), vec2f(1, 0), vec2f(1, 1));
const TAPS = 12;

struct Region { rect: vec4f, look: vec4f, tone: vec4f };
struct Screen { size: vec2f, count: f32, scale: f32 };

@group(0) @binding(0) var<uniform> screen: Screen;
@group(0) @binding(1) var<storage, read> regions: array<Region>;
@group(0) @binding(2) var backdrop: texture_2d<f32>;
@group(0) @binding(3) var backdrop_sampler: sampler;

struct Varying {
	@builtin(position) position: vec4f,
	@location(0) point: vec2f,
	@location(1) @interpolate(flat) index: u32,
};

@vertex fn vertex_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> Varying {
	let rect = regions[index].rect;
	var out: Varying;
	out.point = rect.xy + CORNERS[vertex] * rect.zw;
	out.position = vec4f(out.point / screen.size * vec2f(2, -2) + vec2f(-1, 1), 0, 1);
	out.index = index;
	return out;
}

fn edge_distance(point: vec2f, rect: vec4f, radius: f32) -> f32 {
	let half = rect.zw * 0.5;
	let r = min(radius, min(half.x, half.y));
	let q = abs(point - rect.xy - half) - half + vec2f(r);
	return length(max(q, vec2f(0))) + min(max(q.x, q.y), 0) - r;
}

fn blurred(at: vec2f, reach: f32) -> vec4f {
	var sum = textureSample(backdrop, backdrop_sampler, at / screen.size);
	for (var tap = 0; tap < TAPS; tap += 1) {
		let angle = f32(tap) * 2.39996;
		let spread = reach * sqrt((f32(tap) + 0.5) / f32(TAPS));
		sum += textureSample(backdrop, backdrop_sampler, (at + vec2f(cos(angle), sin(angle)) * spread) / screen.size);
	}
	return sum / f32(TAPS + 1);
}

@fragment fn fragment_main(in: Varying) -> @location(0) vec4f {
	let region = regions[in.index];
	let radius = region.look.x;
	let distance = edge_distance(in.point, region.rect, radius);
	let coverage = clamp(0.5 - distance, 0.0, 1.0);
	if (coverage <= 0.0) { discard; }
	let step = 1.0;
	let normal = normalize(vec2f(
		edge_distance(in.point + vec2f(step, 0), region.rect, radius) - edge_distance(in.point - vec2f(step, 0), region.rect, radius),
		edge_distance(in.point + vec2f(0, step), region.rect, radius) - edge_distance(in.point - vec2f(0, step), region.rect, radius),
	) + vec2f(0.0001));
	let rim = region.look.y * screen.scale;
	let depth = clamp(-distance / rim, 0.0, 1.0);
	let bend = pow(1.0 - depth, 2.0) * region.look.z * screen.scale;
	let seen = blurred(in.point + normal * bend, region.look.w * screen.scale);
	let light = pow(1.0 - depth, 4.0) * (0.35 + 0.35 * max(dot(normal, normalize(vec2f(-0.6, -0.8))), 0.0));
	let alpha = max(seen.a, 0.85);
	let color = mix(seen.rgb, region.tone.yzw * alpha, region.tone.x) + vec3f(light) * alpha;
	return vec4f(color, alpha) * coverage;
}
`;

const panes = new Set<HTMLElement>();
const watchers = new Set<() => void>();
let settleUntil = 0;
let settling = 0;
let listening = false;

function settle() {
	settleUntil = performance.now() + SETTLE_MS;

	if (settling) {
		return;
	}

	const tick = () => {
		watchers.forEach((watch) => watch());
		settling = performance.now() < settleUntil ? requestAnimationFrame(tick) : 0;
	};

	settling = requestAnimationFrame(tick);
}

function settleWhenPanesMove(event: Event) {
	const moved = event.target;

	if (moved instanceof Node && [...panes].some((pane) => moved.contains(pane))) {
		settle();
	}
}

function listenForMotion() {
	if (listening) {
		return;
	}

	listening = true;
	PANE_MOTIONS.forEach((motion) => document.addEventListener(motion, settleWhenPanesMove, true));
}

/**
 * Makes an element a pane of Liquid Glass: the phone's painter bends and blurs what it drew underneath.
 * @param element The element; its border radius shapes the pane.
 * @returns A function that removes the pane.
 */
export function glassPane(element: HTMLElement): () => void {
	panes.add(element);
	listenForMotion();
	settle();

	return () => {
		panes.delete(element);
		settle();
	};
}

/**
 * Makes a ref callback that turns its element into a glass pane until the component that called this goes away.
 * Call it in a component's body.
 * @returns The ref callback.
 */
export function createGlassRef(): (element: HTMLElement) => void {
	let release: (() => void) | undefined;

	onCleanup(() => release?.());

	return (element) => {
		release?.();
		release = glassPane(element);
	};
}

/**
 * Lets a painter know when glass panes appear, move or go away.
 * @param repaint Called on every frame while panes settle.
 * @returns A function that stops watching.
 */
export function watchGlass(repaint: () => void): () => void {
	watchers.add(repaint);

	return () => watchers.delete(repaint);
}

type GlassPass = {
	draw: (encoder: GPUCommandEncoder, target: GPUTexture, canvas: HTMLCanvasElement) => void;
};

function regionsOver(canvas: HTMLCanvasElement): number[] {
	const bounds = canvas.getBoundingClientRect();

	if (bounds.width <= 0 || panes.size === 0) {
		return [];
	}

	const ratio = canvas.width / bounds.width;
	const data: number[] = [];

	for (const pane of panes) {
		if (pane.closest('.android')) {
			continue;
		}

		const rect = pane.getBoundingClientRect();
		const left = Math.max(rect.left, bounds.left);
		const top = Math.max(rect.top, bounds.top);
		const right = Math.min(rect.right, bounds.right);
		const bottom = Math.min(rect.bottom, bounds.bottom);

		if (right <= left || bottom <= top || data.length >= MAX_REGIONS * REGION_FLOATS) {
			continue;
		}

		const style = getComputedStyle(pane);
		const radius = Number.parseFloat(style.borderTopLeftRadius) || 0;
		const strength = Number.parseFloat(style.getPropertyValue('--glass-bend')) || BEND;
		const frost = Number.parseFloat(style.getPropertyValue('--glass-frost')) || FROST;
		const tint = Number.parseFloat(style.getPropertyValue('--glass-tint')) || TINT;
		const shade = Number.parseFloat(style.getPropertyValue('--glass-shade')) || TINT_SHADE;

		data.push(
			(rect.left - bounds.left) * ratio,
			(rect.top - bounds.top) * ratio,
			rect.width * ratio,
			rect.height * ratio,
			radius * ratio,
			RIM_WIDTH,
			strength,
			frost,
			tint,
			shade,
			shade,
			shade,
		);
	}

	return data;
}

/**
 * Builds the pass that paints glass panes over a painted phone frame.
 * @param device The GPU device the painter uses.
 * @param format The canvas texture format.
 * @returns The pass.
 */
export function createGlassPass(device: GPUDevice, format: GPUTextureFormat): GlassPass {
	const module = device.createShaderModule({ code: GLASS_SHADER });
	const pipeline = device.createRenderPipeline({
		layout: 'auto',
		vertex: { module, entryPoint: 'vertex_main' },
		fragment: {
			module,
			entryPoint: 'fragment_main',
			targets: [
				{
					format,
					blend: {
						color: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' },
						alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' },
					},
				},
			],
		},
	});
	const sampler = device.createSampler({ magFilter: 'linear', minFilter: 'linear' });
	const screen = device.createBuffer({
		size: 4 * BYTES_PER_FLOAT,
		usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
	});
	const regions = device.createBuffer({
		size: MAX_REGIONS * REGION_FLOATS * BYTES_PER_FLOAT,
		usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST,
	});
	let backdrop: GPUTexture | undefined;

	function backdropFor(target: GPUTexture): GPUTexture {
		if (backdrop?.width !== target.width || backdrop.height !== target.height) {
			backdrop?.destroy();
			backdrop = device.createTexture({
				size: [target.width, target.height],
				format,
				usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST,
			});
		}

		return backdrop;
	}

	function draw(encoder: GPUCommandEncoder, target: GPUTexture, canvas: HTMLCanvasElement) {
		const data = regionsOver(canvas);

		if (data.length === 0) {
			return;
		}

		const copy = backdropFor(target);
		const count = data.length / REGION_FLOATS;

		device.queue.writeBuffer(
			screen,
			0,
			new Float32Array([target.width, target.height, count, window.devicePixelRatio || 1]),
		);
		device.queue.writeBuffer(regions, 0, new Float32Array(data));
		encoder.copyTextureToTexture({ texture: target }, { texture: copy }, [
			target.width,
			target.height,
		]);

		const pass = encoder.beginRenderPass({
			colorAttachments: [{ view: target.createView(), loadOp: 'load', storeOp: 'store' }],
		});

		pass.setPipeline(pipeline);
		pass.setBindGroup(
			0,
			device.createBindGroup({
				layout: pipeline.getBindGroupLayout(0),
				entries: [
					{ binding: 0, resource: { buffer: screen } },
					{ binding: 1, resource: { buffer: regions } },
					{ binding: 2, resource: copy.createView() },
					{ binding: 3, resource: sampler },
				],
			}),
		);
		pass.draw(6, count);
		pass.end();
	}

	return { draw };
}
