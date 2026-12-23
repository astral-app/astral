const CORNERS = array<vec2f, 6>(vec2f(0, 0), vec2f(1, 0), vec2f(0, 1), vec2f(0, 1), vec2f(1, 0), vec2f(1, 1));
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
