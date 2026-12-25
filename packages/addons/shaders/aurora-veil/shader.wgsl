fn curtain(at: vec2f, time: f32, height: f32) -> f32 {
    let sway = sin(at.x * 5.0 + time * 0.5) * 0.06 + sin(at.x * 11.0 - time * 0.3) * 0.03;
    let folds = 0.65 + 0.35 * sin(at.x * 26.0 + sin(at.y * 4.0 + time) * 2.0);
    return (1.0 - smoothstep(0.0, 0.34, abs(at.y - height - sway))) * folds;
}

fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f {
    let near = curtain(at, time, 0.34);
    let far = curtain(at + vec2f(0.37, 0.0), time * 0.7, 0.62);
    let color = mix(theme_color(0), theme_color(1), far / max(near + far, 0.001));
    return vec4f(color, clamp(near + far, 0.0, 1.0));
}
