const CONTAIN = 1.0;
const STRETCH = 2.0;
const LABEL = 3.0;
const GLYPH = 4.0;
const SHARPER = -0.5;

struct Picture {
	rect: vec4f,
	tint: vec4f,
	radii: vec4f,
	uv: vec4f,
	look: vec4f,
	cut: Cut,
	extra: vec4f,
};

@group(1) @binding(1) var<storage, read> pictures: array<Picture>;
@group(2) @binding(0) var picture: texture_2d<f32>;
@group(2) @binding(1) var picture_sampler: sampler;

struct Varying {
	@builtin(position) position: vec4f,
	@location(0) local: vec2f,
	@location(1) point: vec2f,
	@location(2) @interpolate(flat) index: u32,
};

@vertex fn vertex_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> Varying {
	let placed = &pictures[index];
	let half = (*placed).rect.zw * 0.5;
	let snapped = round((*placed).rect.xy * layer.scale) / layer.scale;
	let start = select((*placed).rect.xy, snapped, (*placed).look.z == LABEL);
	var out: Varying;
	out.local = (CORNERS[vertex] * 2.0 - vec2f(1)) * half;
	out.point = start + half + turned(out.local, (*placed).look.w);
	out.position = on_screen(out.point);
	out.index = index;
	return out;
}

fn fitted(uv: vec2f, box: vec2f, mode: f32) -> vec2f {
	if (mode >= STRETCH) { return uv; }
	let size = vec2f(textureDimensions(picture));
	let ratio = (size.x / size.y) / (box.x / box.y);
	let wide = (ratio > 1.0) != (mode == CONTAIN);
	let zoom = select(vec2f(1, ratio), vec2f(1.0 / ratio, 1), wide);
	return (uv - vec2f(0.5)) * zoom + vec2f(0.5);
}

@fragment fn fragment_main(in: Varying) -> @location(0) vec4f {
	let placed = &pictures[in.index];
	let half = (*placed).rect.zw * 0.5;
	let uv = fitted(in.local / (half * 2.0) + vec2f(0.5), half, (*placed).look.z);
	let texel = textureSampleBias(picture, picture_sampler, (*placed).uv.xy + uv * (*placed).uv.zw, SHARPER);
	let filled = all(uv >= vec2f(0)) && all(uv <= vec2f(1));
	let tint = (*placed).tint;
	let edge = max(fwidth(texel.a), 0.0001) * 0.5;
	let inked = smoothstep(0.5 - edge, 0.5 + edge, texel.a);
	let alpha = select(texel.a, inked, (*placed).look.z == GLYPH);
	let tinted = vec4f(tint.rgb * alpha * tint.a, alpha * tint.a);
	let mask = kept(in.point, (*placed).cut, (*placed).extra.x) * covered(rounded(in.local, half, (*placed).radii));
	let color = select(texel * (*placed).look.y, tinted, (*placed).look.x > 0.5) * mask;
	if (!filled || color.a <= 0.0) { discard; }
	return color;
}
