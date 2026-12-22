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
