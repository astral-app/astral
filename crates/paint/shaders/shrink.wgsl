@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;

struct Varying {
	@builtin(position) position: vec4f,
	@location(0) uv: vec2f,
};

@vertex fn vertex_main(@builtin(vertex_index) vertex: u32) -> Varying {
	let corner = vec2f(f32(vertex & 1u), f32(vertex >> 1u)) * 2.0;
	var out: Varying;
	out.position = vec4f(corner * vec2f(2, -2) + vec2f(-1, 1), 0, 1);
	out.uv = corner;
	return out;
}

@fragment fn fragment_main(in: Varying) -> @location(0) vec4f {
	return textureSample(picture, picture_sampler, in.uv);
}
