use astral_paint::Canvas;
use astral_tools::studio_ink::{icon_files, icon_name};
use astral_tools::studio_screenshot::{paint, stacked};
use resvg::tiny_skia::Pixmap;
use serde_json::{Value, json};

const SCALE: u32 = 3;

fn node(kind: &str, props: &Value, children: &[Value]) -> Value {
    json!({ "kind": kind, "props": props, "children": children })
}

fn screen(children: &[Value]) -> Value {
    node(
        "view",
        &json!({ "width": "fill", "height": "fill", "background": "#101010ff" }),
        children,
    )
}

fn painted(tree: &Value) -> Option<Pixmap> {
    if Canvas::new(1, 1, 1.0, [0.0; 4]).is_err() {
        return None;
    }

    let shot = paint(tree, true).expect("a screenshot");

    Some(Pixmap::decode_png(&shot.png).expect("a png"))
}

fn colours_in(picture: &Pixmap, [left, top, width, height]: [u32; 4]) -> Vec<[u8; 3]> {
    (top * SCALE..(top + height) * SCALE)
        .flat_map(|y| (left * SCALE..(left + width) * SCALE).map(move |x| (x, y)))
        .filter_map(|(x, y)| picture.pixel(x, y))
        .map(|pixel| [pixel.red(), pixel.green(), pixel.blue()])
        .collect()
}

#[test]
fn boxes_are_painted_where_the_layout_puts_them() {
    let square = node(
        "view",
        &json!({ "width": 40, "height": 40, "background": "#ff0000ff" }),
        &[],
    );
    let Some(picture) = painted(&screen(&[square])) else {
        return;
    };

    assert_eq!(colours_in(&picture, [20, 20, 1, 1])[0], [255, 0, 0]);
    assert_eq!(colours_in(&picture, [200, 200, 1, 1])[0], [16, 16, 16]);
}

#[test]
fn text_is_painted_in_its_colour() {
    let words = node(
        "text",
        &json!({ "text": "Hello", "fontSize": 32, "color": "#00ff00ff" }),
        &[],
    );
    let Some(picture) = painted(&screen(&[words])) else {
        return;
    };
    let inked = colours_in(&picture, [0, 0, 100, 40])
        .into_iter()
        .filter(|colour| *colour == [0, 255, 0])
        .count();

    assert!(inked > 200, "{inked} fully inked pixels");
}

#[test]
fn discords_icons_take_their_tint() {
    let icon = node(
        "image",
        &json!({ "uri": "res://ic_mana_gift", "tint": "#0000ffff", "width": 48, "height": 48 }),
        &[],
    );
    let Some(picture) = painted(&screen(&[icon])) else {
        return;
    };

    assert!(colours_in(&picture, [0, 0, 48, 48]).contains(&[0, 0, 255]));
}

#[test]
fn pictures_that_cannot_be_read_are_named() {
    if Canvas::new(1, 1, 1.0, [0.0; 4]).is_err() {
        return;
    }

    let picture = node(
        "image",
        &json!({ "uri": "https://example.com/a.png", "width": 48, "height": 48 }),
        &[],
    );
    let shot = paint(&screen(&[picture]), true).expect("a screenshot");

    assert_eq!(shot.missing, ["https://example.com/a.png"]);
}

#[test]
fn full_screen_children_and_banners_are_painted_as_layers() {
    let full = |name: &str| node("stack", &json!({ "height": "fill", "key": name }), &[]);
    let banner = node("banner", &json!({}), &[]);
    let pages = node("view", &json!({}), &[full("below"), full("above")]);
    let covered = node("view", &json!({}), &[full("page"), banner]);

    assert_eq!(stacked(&pages), [full("below"), full("above")]);
    assert_eq!(stacked(&covered).len(), 2);
    assert_eq!(stacked(&covered)[1]["children"][0]["kind"], "banner");
}

#[test]
fn icons_are_found_under_the_names_discord_uses() {
    assert_eq!(icon_name("res://ic_mana_gift@3x.png#4"), "ic_mana_gift");

    for name in ["ic_mana_gift", "astral_logo", "rn_status_idle"] {
        assert!(
            icon_files(name).iter().any(|file| file.is_file()),
            "{name}"
        );
    }
}
