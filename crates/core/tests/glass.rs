use astral_core::app::glass::{Area, Glass, Style, is_bar, wanted};
use astral_core::lua::host::theme_elements;
use astral_core::plugins::themes::theme_style;
use astral_core::wire::abi::{AstralNodePatch, PATCH_BACKGROUND, PATCH_PROPS};
use serde_json::{Value, json};

const SCREEN: Area = Area {
    x: 0.0,
    y: 0.0,
    width: 393.0,
    height: 852.0,
};

fn themed(theme: &Value) -> Value {
    theme_style(theme, &Value::Null, &Value::Null)
}

fn bar(y: f64, width: f64, height: f64) -> bool {
    is_bar(
        Area {
            x: 0.0,
            y,
            width,
            height,
        },
        SCREEN,
    )
}

fn patched(rules: &Value) -> AstralNodePatch {
    let style = themed(&json!({ "elements": rules }));
    theme_elements::set(theme_elements::parse(&style["elements"]));
    let mut patch = AstralNodePatch::default();
    theme_elements::apply("you-bar-card", "stack", &mut patch);
    theme_elements::set(Vec::new());
    patch
}

#[test]
fn a_theme_chooses_its_glass() {
    let clear = themed(&json!({ "glass": { "style": "clear", "tint": "#805865F2" } }));
    assert_eq!(
        wanted(&clear, false),
        Glass {
            style: Style::Clear,
            tint: 0x8058_65F2
        }
    );
    let plain = themed(&json!({}));
    assert_eq!(wanted(&plain, false).style, Style::Off);
    assert_eq!(wanted(&plain, true).style, Style::Regular);
}

#[test]
fn only_bars_low_on_the_screen_turn_into_glass() {
    assert!(bar(760.0, 377.0, 80.0));
    assert!(!bar(0.0, 393.0, 98.0));
    assert!(!bar(0.0, 393.0, 852.0));
    assert!(!bar(760.0, 60.0, 60.0));
    assert!(!bar(760.0, 377.0, 0.0));
}

#[test]
fn an_element_turns_into_glass_only_where_the_phone_has_it() {
    let rule = json!([{ "id": "you-bar-card", "glass": true, "background": "#1e1b2e" }]);

    theme_elements::allow_glass(false);
    assert_eq!(patched(&rule).fields, PATCH_BACKGROUND);

    theme_elements::allow_glass(true);
    let patch = patched(&rule);
    theme_elements::allow_glass(false);
    assert_eq!(patch.fields, PATCH_PROPS);
    let props = patch.props.expect("named properties");
    assert_eq!(props["background"], json!(0));
    assert_eq!(props["blur"]["tint"], json!(0xFF1E_1B2E_u32));
}
