const STRETCH_EVENNESS = 0.3;
const CORNERS = array<vec2f, 6>(vec2f(0, 0), vec2f(1, 0), vec2f(0, 1), vec2f(0, 1), vec2f(1, 0), vec2f(1, 1));

struct Layer { size: vec2f, shift: vec2f, clip: vec4f, radii: vec4f, scale: f32, stretch: vec2f, viewport: vec4f };
struct Cut { clip: vec4f, radii: vec4f, hole: vec4f };

@group(0) @binding(0) var<uniform> layer: Layer;

fn stretched(place: f32, amount: f32) -> f32 {
	let along = select(place, 1.0 - place, amount < 0.0);
	let more = abs(amount);
	let left = 1.0 / (1.0 + more) - along;
	let moved = 1.0 - left * (1.0 + STRETCH_EVENNESS * more) / (1.0 - (1.0 - STRETCH_EVENNESS) * more * left);
	return select(moved, 1.0 - moved, amount < 0.0);
}

fn on_screen(point: vec2f) -> vec4f {
	let shown = point + layer.shift;
	let place = (shown - layer.viewport.xy) / max(layer.viewport.zw, vec2f(1));
	let pulled = layer.viewport.xy + vec2f(stretched(place.x, layer.stretch.x), stretched(place.y, layer.stretch.y)) * layer.viewport.zw;
	let seen = select(shown, pulled, layer.stretch != vec2f(0));
	return vec4f(seen / layer.size * vec2f(2, -2) + vec2f(-1, 1), 0, 1);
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
