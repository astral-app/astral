use astral_core::app::living::{FIELD, NONE, SCENES, choice, chosen, layers};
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
