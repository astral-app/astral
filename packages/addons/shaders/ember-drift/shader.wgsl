fn chance(cell: vec2f) -> f32 {
    return fract(sin(dot(cell, vec2f(41.3, 289.1))) * 4375.85);
}

fn sparks(at: vec2f, time: f32, count: f32) -> f32 {
    let moved = vec2f(at.x * count, at.y * count + time * 0.25);
    let cell = floor(moved);
    let seed = chance(cell);
    let center = vec2f(0.3 + 0.4 * seed + 0.15 * sin(time + seed * 6.28), 0.5);
    let flicker = 0.6 + 0.4 * sin(time * 2.0 + seed * 40.0);
    return (1.0 - smoothstep(0.0, 0.12, distance(fract(moved), center))) * flicker * step(0.55, seed);
}

fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f {
    let place = vec2f(at.x, at.y * size.y / size.x);
    let near = sparks(place, time, 5.0);
    let far = sparks(place + vec2f(0.4, 0.7), time * 0.6, 9.0) * 0.6;
    let light = clamp(near + far, 0.0, 1.0);
    let color = mix(theme_color(0), theme_color(1), near);
    return vec4f(color, light);
}
