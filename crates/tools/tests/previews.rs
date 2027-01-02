use astral_graphics::{picture_file, svg};
use astral_paint::Canvas;
use astral_tools::preview_card;
use astral_tools::studio_screenshot::paint;
use serde_json::json;

const RED: &str = "
    struct Numbers { clock: vec4<f32> }
    @group(0) @binding(0) var<uniform> numbers: Numbers;

    @vertex fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
        let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
        return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
    }

    @fragment fn fs_main() -> @location(0) vec4<f32> {
        return vec4<f32>(numbers.clock.x, 0.0, 0.0, 1.0);
    }
";

fn screen(bar_at: u32) -> Vec<u8> {
    let drawing = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 393 852'><rect width='393' height='852' fill='#202020'/><rect y='{bar_at}' width='393' height='10' fill='#ff0000'/></svg>"
    );

    svg::png(drawing.as_bytes(), 393, 852).expect("a picture")
}

#[test]
fn a_comparison_finds_the_rows_that_differ() {
    assert_eq!(
        picture_file::changed_rows(&screen(100), &screen(300)),
        Some((100, 309))
    );
    assert_eq!(picture_file::changed_rows(&screen(100), &screen(100)), None);
}

#[test]
fn a_page_picture_is_shrunk_to_its_width() {
    let small = picture_file::webp(&screen(0), 131).expect("a picture");

    assert_eq!(picture_file::size(&small), Some([131, 284]));
}

#[test]
fn every_addon_gets_a_card_of_the_size_links_use() {
    let pictures = [screen(400), screen(500)];

    for card in [
        preview_card::draw(&pictures, true),
        preview_card::draw(&pictures[..1], false),
        preview_card::plain().map_err(|error| error.to_string()),
    ] {
        assert_eq!(
            picture_file::size(&card.expect("a card")),
            Some([1200, 630])
        );
    }
}

#[test]
fn a_screenshot_shows_a_shader_with_its_numbers() {
    if Canvas::new(1, 1, 1.0, [0.0; 4]).is_err() {
        return;
    }

    let tree = json!({
        "id": 1, "kind": "view", "props": { "width": "fill", "height": "fill" },
        "children": [{
            "id": 2, "kind": "shader", "children": [],
            "props": { "width": "fill", "height": "fill", "shaderSource": RED, "uniforms": [1.0, 0.0, 0.0, 0.0] },
        }],
    });
    let shot = paint(&tree, true).expect("a screenshot");

    assert_eq!(picture_file::average(&shot.png), Some([255, 0, 0]));
}
