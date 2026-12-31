use astral_core::app::living::{FIELD, NONE, SCENES, choice, chosen, layers, painting};
use astral_core::app::theme_editor::with_value;
use astral_core::plugins::themes::theme_style;
use serde_json::{Value, json};

fn styled(living: &Value) -> Value {
    theme_style(&json!({ "living": living }), &json!({}), &json!({}))
}

#[test]
fn every_scene_draws_three_pictures_that_cover_the_chat_while_they_drift() {
    for scene in SCENES {
        let drawn = layers(&styled(&json!({ "scene": scene.name })));
        assert_eq!(drawn.len(), 3, "{}", scene.name);

        for layer in drawn {
            let motion = layer.motion;
            let spare = (motion.scale - 1.0) / 2.0;
            assert!(layer.picture.starts_with("res://astral_image_"));
            assert!(motion.looping && motion.duration_ms >= 7000.0);
            assert!(motion.x.abs() <= 320.0 * spare, "{}", scene.name);
            assert!(motion.y.abs() <= 480.0 * spare, "{}", scene.name);
        }
    }
}

#[test]
fn a_theme_picks_its_colors_and_speed_within_limits() {
    let plain = layers(&styled(&json!({ "scene": "waves" })));
    let red = layers(&styled(
        &json!({ "scene": "waves", "colors": ["#FF0000"], "speed": 100 }),
    ));
    assert_ne!(plain[0].picture, red[0].picture);
    assert_eq!(red[0].motion.duration_ms * 3.0, plain[0].motion.duration_ms);
    assert!(layers(&styled(&json!({ "scene": "lava" }))).is_empty());
    assert!(layers(&styled(&json!({}))).is_empty());
}

#[test]
fn choosing_none_takes_the_scene_out_of_the_theme() {
    let aurora = with_value(json!({}), FIELD, choice("aurora"));
    assert_eq!(chosen(&aurora), "aurora");
    let none = with_value(aurora, FIELD, choice(NONE));
    assert_eq!(chosen(&none), NONE);
    assert!(none.get("living").is_none());
}

const STRIPES: &str = "fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f {
    let wave = 0.5 + 0.5 * sin(at.y * size.y / 40.0 + time);
    return vec4f(mix(theme_color(0), theme_color(1), wave), 0.8);
}";

fn shader(source: &str) -> Value {
    json!({ "id": "stripes", "source": source })
}

#[test]
fn a_shader_brings_its_own_colors_or_takes_the_themes() {
    let mut stripes = shader(STRIPES);
    stripes["speed"] = json!(2);
    let theme = styled(&json!({ "colors": ["#00FF00"] }));
    let borrowed = painting(&stripes, &theme).expect("it compiles");

    assert_eq!(borrowed.speed, 2.0);
    assert_eq!(
        &borrowed.inputs[..8],
        [0.0, 1.0, 2.0, 0.0, 0.0, 1.0, 0.0, 1.0]
    );

    stripes["colors"] = json!(["#FF0000", "#0000FF"]);
    let own = painting(&stripes, &theme).expect("it compiles");

    assert_eq!(&own.inputs[..8], [0.0, 2.0, 2.0, 0.0, 1.0, 0.0, 0.0, 1.0]);
    assert_eq!(own.inputs[20..], [0.0, 3600.0, 0.0, 0.0]);
    assert!(!own.listens && !own.wakes);
    assert!(own.source.contains("#include <metal_stdlib>"));
    assert!(own.source.contains("vs_main(") && own.source.contains("fs_main("));
    assert!(own.source.contains("[[buffer(0)]]") && !own.source.contains("fake"));
}

#[test]
fn the_flash_check_sends_messages_as_fast_as_a_shader_hears_of_them() {
    use astral_core::render::shader::SHORTEST_QUIET_SECONDS;
    use astral_core::wire::chat_pulse::{Happening, Pulse, SHORTEST_QUIET_MS};

    assert_eq!(SHORTEST_QUIET_SECONDS * 1000.0, SHORTEST_QUIET_MS);

    let mut pulse = Pulse::new();
    let mut quiet = f32::MAX;
    let mut restarts = 0;

    for index in 0..100 {
        let now = f64::from(index) * 100.0;
        pulse.note(1, Happening::Message { author: 1 }, now);
        let next = pulse.numbers(1, now)[1];
        restarts += u32::from(next < quiet);
        quiet = next;
    }

    assert_eq!(restarts, 25, "two and a half times a second");
}

#[test]
fn a_shader_hears_the_chat_only_when_it_asks() {
    let theme = styled(&json!({}));
    let lively = STRIPES.replace(
        "+ time)",
        "+ time * chat_liveliness() + chat_typing() - chat_quiet_seconds())",
    );
    let reading = painting(&shader(&lively), &theme).expect("it compiles");
    assert!(reading.listens && !reading.wakes);

    let mut waiting = shader(STRIPES);
    waiting["wakes_on_messages"] = json!(true);
    let waiting = painting(&waiting, &theme).expect("it compiles");
    assert!(waiting.listens && waiting.wakes);
    assert_eq!(waiting.inputs[23], 1.0);

    let whole = astral_core::render::shader::framed(&lively).expect("a shader");
    astral_core::render::shader::gl::translated(&whole).expect("OpenGL ES");
    astral_core::render::shader::vulkan::translated(&whole).expect("Vulkan");
}

#[test]
fn a_shader_is_translated_for_both_graphics_libraries_of_android() {
    let whole = astral_core::render::shader::framed(STRIPES).expect("a shader");
    let (corners, points) = astral_core::render::shader::gl::translated(&whole).expect("OpenGL ES");
    let vulkan = astral_core::render::shader::vulkan::translated(&whole).expect("Vulkan");

    assert!(corners.starts_with("#version 300 es") && corners.contains("gl_VertexID"));
    assert!(points.starts_with("#version 300 es") && points.contains("uniform"));
    assert!(points.contains("vec4 paint("));
    assert_eq!(vulkan.first(), Some(&0x0723_0203));
}

#[test]
fn a_broken_shader_says_which_line_is_wrong() {
    let reason = |source: &str| {
        painting(&shader(source), &styled(&json!({}))).expect_err("it does not compile")
    };

    assert!(reason(&STRIPES.replace("time);", "tide);")).starts_with("line 2: "));
    assert!(reason("fn draw() {}").contains("paint"));
    assert!(reason(&" ".repeat(17_000)).contains("longer"));
    assert!(
        !reason("fn paint(at: vec2f, size: vec2f, time: f32) -> f32 { return 1.0; }").is_empty()
    );
}
