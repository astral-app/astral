fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f {
    var place = vec2f(at.x, at.y * size.y / size.x) * 6.0;
    var light = 0.0;

    for (var turn = 1.0; turn <= 4.0; turn += 1.0) {
        place += vec2f(sin(place.y + time * 0.4 * turn), cos(place.x - time * 0.3 * turn)) * 0.7;
        light += 0.12 / (0.15 + abs(sin(place.x + place.y)));
    }

    let ripple = clamp(light * 0.35, 0.0, 1.0);
    let color = mix(theme_color(0), theme_color(1), ripple);
    let depth = 1.0 - at.y * 0.4;
    return vec4f(color, depth);
}
