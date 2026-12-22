use astral_tools::render::{Fonts, gpu_png, parse_spec, png};
use resvg::tiny_skia::Pixmap;
use serde_json::json;

fn rendered(kind: &str, spec: &serde_json::Value) -> Option<Pixmap> {
    let fonts = Fonts::load("", "").ok()?;
    let bytes = png(kind, spec, 390.0, 1.0, &fonts, true).expect("render");

    Some(Pixmap::decode_png(&bytes).expect("png"))
}

#[test]
fn sheet_grows_with_its_items() {
    let short = json!({ "title": "Title", "compact": true });
    let long = json!({
        "title": "Title",
        "compact": true,
        "items": [{ "type": "text", "text": "Body" }, { "type": "divider" }],
        "footer": [{ "type": "buttons", "buttons": [{ "label": "Close" }] }]
    });

    let (Some(short), Some(long)) = (rendered("sheet", &short), rendered("sheet", &long)) else {
        return;
    };

    assert_eq!(short.width(), 390);
    assert!(long.height() > short.height() + 44);
}

#[test]
fn buttons_paint_their_style_color() {
    let spec = json!({
        "compact": true,
        "items": [{ "type": "buttons", "buttons": [{ "label": "", "style": "danger" }] }]
    });

    let Some(image) = rendered("sheet", &spec) else {
        return;
    };

    let red = image
        .pixels()
        .iter()
        .filter(|pixel| pixel.red() == 0xDA && pixel.green() == 0x37 && pixel.blue() == 0x3C)
        .count();
    assert!(red > 300 * 30);
}

#[test]
fn toast_renders_its_card() {
    assert!(
        rendered("toast", &json!({ "title": "Saved" })).is_none_or(|image| image.height() > 30)
    );
}

#[test]
fn unknown_kinds_are_refused() {
    let Ok(fonts) = Fonts::load("", "") else {
        return;
    };

    assert!(png("dialog", &json!({}), 390.0, 1.0, &fonts, true).is_err());
}

const GOLDENS: [&str; 4] = ["sheet", "toast", "insert", "decoration"];
const CHANNEL_TOLERANCE: u8 = 24;
const DIFFERING_PIXELS: usize = 40;

fn fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn pinned_fonts() -> Fonts {
    Fonts::load(
        &fixture("fonts/OpenSans-Regular.ttf").to_string_lossy(),
        &fixture("fonts/SpaceMono-Regular.ttf").to_string_lossy(),
    )
    .expect("pinned fonts")
}

fn differing(left: &Pixmap, right: &Pixmap) -> usize {
    left.pixels()
        .iter()
        .zip(right.pixels())
        .filter(|(one, other)| {
            [
                one.red().abs_diff(other.red()),
                one.green().abs_diff(other.green()),
                one.blue().abs_diff(other.blue()),
                one.alpha().abs_diff(other.alpha()),
            ]
            .into_iter()
            .any(|difference| difference > CHANNEL_TOLERANCE)
        })
        .count()
}

#[test]
fn renders_match_their_goldens() {
    let fonts = pinned_fonts();
    let update = std::env::var_os("ASTRAL_UPDATE_GOLDENS").is_some();

    for kind in GOLDENS {
        let spec = parse_spec(
            kind,
            &std::fs::read_to_string(fixture(&format!("render/{kind}.toml"))).expect("spec"),
        )
        .expect("spec toml");
        let bytes = png(kind, &spec, 390.0, 2.0, &fonts, true).expect("render");
        let golden = fixture(&format!("render/{kind}.png"));

        if update {
            std::fs::write(&golden, &bytes).expect("write golden");
            continue;
        }

        let expected = Pixmap::decode_png(&std::fs::read(&golden).expect("golden")).expect("png");
        let actual = Pixmap::decode_png(&bytes).expect("png");
        assert_eq!(
            (actual.width(), actual.height()),
            (expected.width(), expected.height()),
            "{kind} changed size; rerun with ASTRAL_UPDATE_GOLDENS=1 if intended"
        );
        let changed = differing(&actual, &expected);
        assert!(
            changed <= DIFFERING_PIXELS,
            "{kind} differs from its golden in {changed} pixels; rerun with ASTRAL_UPDATE_GOLDENS=1 if intended"
        );
    }
}

#[test]
fn inserts_draw_their_background() {
    let spec = json!({ "type": "view", "background": 0xFF00_FF00u32, "width": 100, "height": 40 });
    let image = Pixmap::decode_png(
        &png("insert", &spec, 390.0, 1.0, &pinned_fonts(), true).expect("render"),
    )
    .expect("png");
    let green = image
        .pixels()
        .iter()
        .filter(|pixel| pixel.green() == 0xFF && pixel.red() == 0 && pixel.blue() == 0)
        .count();
    assert!(green >= 100 * 40 - 50);
}

#[test]
fn decorations_draw_pill_gradients() {
    let spec = json!({ "author": "", "tags": [{ "text": "OP", "shape": "op", "colors": [0xFFFF_0000u32, 0xFF00_00FFu32] }] });
    let image = Pixmap::decode_png(
        &png("decoration", &spec, 390.0, 1.0, &pinned_fonts(), true).expect("render"),
    )
    .expect("png");
    let reddish = image
        .pixels()
        .iter()
        .any(|pixel| pixel.red() > 200 && pixel.blue() < 60);
    let bluish = image
        .pixels()
        .iter()
        .any(|pixel| pixel.blue() > 200 && pixel.red() < 60);
    assert!(reddish && bluish);
}

const GPU_EDGE_SHARE: f32 = 0.02;

#[test]
fn gpu_renders_match_the_cpu_goldens_apart_from_edges() {
    if astral_paint::Canvas::new(1, 1, 1.0, [0.0; 4]).is_err() {
        return;
    }

    let fonts = pinned_fonts();

    for kind in GOLDENS {
        let spec = parse_spec(
            kind,
            &std::fs::read_to_string(fixture(&format!("render/{kind}.toml"))).expect("spec"),
        )
        .expect("spec toml");
        let bytes = gpu_png(kind, &spec, 390.0, 2.0, &fonts, true).expect("gpu render");
        let golden = fixture(&format!("render/{kind}.png"));
        let expected = Pixmap::decode_png(&std::fs::read(&golden).expect("golden")).expect("png");
        let actual = Pixmap::decode_png(&bytes).expect("png");

        assert_eq!(
            (actual.width(), actual.height()),
            (expected.width(), expected.height())
        );

        let allowed = (expected.pixels().len() as f32 * GPU_EDGE_SHARE) as usize;
        let changed = differing(&actual, &expected);
        assert!(
            changed <= allowed,
            "{kind} on the GPU differs from its golden in {changed} pixels, more than {allowed}"
        );
    }
}
