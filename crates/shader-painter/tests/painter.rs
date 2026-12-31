use astral_shader_painter::Painter;

const SCREEN: [f32; 2] = [390.0, 844.0];
const COLORS: [u32; 2] = [0xFFFF_FFFF, 0xFFFF_0000];

fn point(source: &str, seconds: f64) -> Vec<u8> {
    Painter::new(source, &COLORS)
        .and_then(|painter| painter.picture(seconds, [1, 1], SCREEN))
        .unwrap()
}

fn gray(expression: &str) -> u8 {
    point(
        &format!(
            "fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f {{ return vec4f(vec3f({expression}), 1.0); }}"
        ),
        2.0,
    )[0]
}

#[test]
fn numbers_vectors_and_functions_give_what_a_graphics_card_would() {
    for (expression, wanted) in [
        ("0.5", 128),
        ("at.x", 128),
        ("time / 4.0", 128),
        ("size.x / 780.0", 128),
        ("fract(time + 0.2)", 51),
        ("mix(0.0, 1.0, 0.2)", 51),
        ("smoothstep(0.0, 1.0, 0.5)", 128),
        ("step(0.5, at.y)", 255),
        ("length(vec2f(0.3, 0.4))", 128),
        ("dot(vec3f(0.1, 0.2, 0.3), vec3f(1.0, 1.0, 0.0))", 77),
        ("(mat2x2f(0.0, 1.0, 1.0, 0.0) * vec2f(0.2, 0.7)).x", 179),
        ("f32((7u ^ 2u) % 4u) / 5.0", 51),
        ("f32(i32(time) << 1u) / 20.0", 51),
        ("select(0.2, 0.8, at.x > 0.4)", 204),
        ("clamp(3.0, 0.0, 0.2)", 51),
        ("vec4f(0.1, 0.2, 0.3, 0.4).zyx.y", 51),
        ("theme_color(1).r * 0.2", 51),
        ("theme_color(2).g * 0.2", 51),
        ("theme_color(1).g", 0),
        ("bitcast<f32>(0x3f000000u)", 128),
    ] {
        assert!(
            gray(expression).abs_diff(wanted) <= 1,
            "{expression}: {}",
            gray(expression)
        );
    }
}

#[test]
fn loops_branches_and_calls_run() {
    let source = "
const STEPS = array<f32, 3>(0.1, 0.2, 0.3);
fn total(count: i32) -> f32 {
    var sum = 0.0;
    var steps = STEPS;
    for (var index = 0; index < count; index++) {
        if index == 1 { continue; }
        sum += steps[index];
    }
    var color = vec3f(0.0);
    color.y = sum;
    switch count {
        case 1: { return 0.0; }
        case 2, 3: { color.y *= 2.0; }
        default: {}
    }
    return color.y;
}
fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f {
    return vec4f(vec3f(total(3)), 0.5);
}";

    assert_eq!(point(source, 0.0), [102, 102, 102]);
}

#[test]
fn what_cannot_be_painted_is_an_error() {
    let failure = |source: &str| {
        Painter::new(source, &COLORS)
            .and_then(|painter| painter.picture(0.0, [1, 1], SCREEN))
            .unwrap_err()
    };

    assert!(
        failure(
            "fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f { return vec4f(dpdx(at.x)); }"
        )
        .contains("dpdx")
    );
    assert!(failure("fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f { loop { if time > 9.0 { break; } } return vec4f(1.0); }").contains("loop"));
    assert!(!failure("fn other() {}").is_empty());
}
