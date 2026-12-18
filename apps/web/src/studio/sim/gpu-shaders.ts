const COMMON = `const CORNERS = array<vec2f, 6>(vec2f(0, 0), vec2f(1, 0), vec2f(0, 1), vec2f(0, 1), vec2f(1, 0), vec2f(1, 1));

struct Layer { size: vec2f, shift: vec2f, clip: vec4f, radii: vec4f, scale: f32 };
struct Cut { clip: vec4f, radii: vec4f, hole: vec4f };

@group(0) @binding(0) var<uniform> layer: Layer;

fn on_screen(point: vec2f) -> vec4f {
	return vec4f((point + layer.shift) / layer.size * vec2f(2, -2) + vec2f(-1, 1), 0, 1);
}

fn turned(offset: vec2f, degrees: f32) -> vec2f {
	let angle = radians(degrees);
	return vec2f(offset.x * cos(angle) - offset.y * sin(angle), offset.x * sin(angle) + offset.y * cos(angle));
}

fn rounded(local: vec2f, half: vec2f, radii: vec4f) -> f32 {
	let top = select(radii.x, radii.y, local.x > 0);
	let bottom = select(radii.w, radii.z, local.x > 0);
	let r = min(select(top, bottom, local.y > 0), min(half.x, half.y));
	let q = abs(local) - half + vec2f(r);
	return length(max(q, vec2f(0))) + min(max(q.x, q.y), 0) - r;
}

fn distance_to(point: vec2f, frame: vec4f, radii: vec4f) -> f32 {
	return rounded(point - frame.xy - frame.zw * 0.5, frame.zw * 0.5, radii);
}

fn covered(distance: f32) -> f32 {
	return clamp(0.5 - distance * layer.scale, 0.0, 1.0);
}

fn kept(point: vec2f, cut: Cut, hole_radius: f32) -> f32 {
	let clipped = select(covered(distance_to(point, cut.clip, cut.radii)), 1.0, cut.clip.z < 0);
	let punched = select(1.0 - covered(distance_to(point, cut.hole, vec4f(hole_radius))), 1.0, cut.hole.z < 0);
	let layered = select(covered(distance_to(point + layer.shift, layer.clip, layer.radii)), 1.0, layer.clip.z < 0);
	return clipped * punched * layered;
}
`;

/** Paints boxes: fills, gradients, borders and shadows with rounded corners. */
export const SHAPE_SHADER = `${COMMON}
struct Shape {
	rect: vec4f,
	fill: vec4f,
	border_color: vec4f,
	radii: vec4f,
	sides: vec4f,
	look: vec4f,
	cut: Cut,
	extra: vec4f,
	colors: array<vec4f, 4>,
	positions: vec4f,
};

@group(1) @binding(0) var<storage, read> shapes: array<Shape>;

struct Varying {
	@builtin(position) position: vec4f,
	@location(0) local: vec2f,
	@location(1) point: vec2f,
	@location(2) @interpolate(flat) index: u32,
};

@vertex fn vertex_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> Varying {
	let shape = &shapes[index];
	let half = (*shape).rect.zw * 0.5;
	let reach = half + vec2f((*shape).extra.y);
	var out: Varying;
	out.local = (CORNERS[vertex] * 2.0 - vec2f(1)) * reach;
	out.point = (*shape).rect.xy + half + turned(out.local, (*shape).look.w);
	out.position = on_screen(out.point);
	out.index = index;
	return out;
}

fn gradient(index: u32, local: vec2f, half: vec2f) -> vec4f {
	let shape = &shapes[index];
	let angle = radians((*shape).look.y);
	let direction = vec2f(sin(angle), -cos(angle));
	let reach = abs(half.x * 2.0 * direction.x) + abs(half.y * 2.0 * direction.y);
	let t = dot(local, direction) / max(reach, 0.0001) + 0.5;
	var color = (*shape).colors[0];
	for (var stop = 1u; stop < u32((*shape).look.z); stop += 1u) {
		let start = (*shape).positions[stop - 1u];
		let end = (*shape).positions[stop];
		color = mix(color, (*shape).colors[stop], clamp((t - start) / max(end - start, 0.0001), 0.0, 1.0));
	}
	return color;
}

fn on_drawn_side(local: vec2f, half: vec2f, sides: vec4f) -> bool {
	let gaps = vec4f(local.x + half.x, local.y + half.y, half.x - local.x, half.y - local.y);
	let nearest = min(min(gaps.x, gaps.y), min(gaps.z, gaps.w));
	return any((gaps <= vec4f(nearest + 0.01)) & (sides > vec4f(0.5)));
}

@fragment fn fragment_main(in: Varying) -> @location(0) vec4f {
	let shape = &shapes[in.index];
	let half = (*shape).rect.zw * 0.5;
	let distance = rounded(in.local, half, (*shape).radii);
	let blur = (*shape).extra.y;
	let mask = kept(in.point, (*shape).cut, (*shape).extra.x);
	if (blur > 0.0) {
		let shade = (*shape).fill.a * (1.0 - smoothstep(-blur, blur, distance)) * mask;
		return vec4f((*shape).fill.rgb * shade, shade);
	}
	let border = (*shape).look.x;
	let ring = border > 0.0 && on_drawn_side(in.local, half, (*shape).sides);
	let in_border = select(0.0, clamp(0.5 + (distance + border) * layer.scale, 0.0, 1.0), ring);
	var base = (*shape).fill;
	if ((*shape).look.z > 0.5) {
		let over = gradient(in.index, in.local, half);
		let alpha = over.a + base.a * (1.0 - over.a);
		base = vec4f((over.rgb * over.a + base.rgb * base.a * (1.0 - over.a)) / max(alpha, 0.0001), alpha);
	}
	let line = (*shape).border_color;
	let edge = in_border * line.a;
	let alpha = edge + base.a * (1.0 - edge);
	let color = line.rgb * edge + base.rgb * base.a * (1.0 - edge);
	let seen = covered(distance) * mask;
	if (alpha * seen <= 0.0) { discard; }
	return vec4f(color, alpha) * seen;
}
`;

/** Paints pictures, tinted icons and labels, fitted into rounded frames. */
export const IMAGE_SHADER = `${COMMON}
const CONTAIN = 1.0;
const STRETCH = 2.0;
const LABEL = 3.0;
const GLYPH = 4.0;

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
	let texel = textureSample(picture, picture_sampler, (*placed).uv.xy + uv * (*placed).uv.zw);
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
`;
