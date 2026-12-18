use astral_core::support::generated_images;

use crate::support::{self, developer_settings, eval};

const DRAW: &str = r#"
local drawn = canvas.new(4, 3)
drawn:fill(0xFF0000)
drawn:set(1, 1, 0x00FF00)
return astral.images.from_png(drawn:topng())
"#;

fn png_size(png: &[u8]) -> (u32, u32) {
    let number = |at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);

    (number(16), number(20))
}

#[test]
fn a_canvas_drawing_becomes_an_image_nodes_can_show() {
    let root = std::env::temp_dir().join(format!("astral-generated-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("plugins")).expect("plugins");
    support::start_host_with(&root, developer_settings(&root), None, true);

    let uri = eval("astral.cutout", DRAW);
    let name = uri
        .strip_prefix("res://")
        .unwrap_or_else(|| panic!("{uri}"));
    assert!(generated_images::is_name(name), "{uri}");

    let png = generated_images::image(name).expect("the registered png");
    assert!(generated_images::is_png(&png));
    assert_eq!(png_size(&png), (4, 3));
    assert_eq!(eval("astral.cutout", DRAW), uri);

    let refused = eval(
        "astral.cutout",
        "local ok = pcall(astral.images.from_png, 'not a png') return ok",
    );
    assert_eq!(refused, "false");

    support::stop_host();
    let _ = std::fs::remove_dir_all(root);
}
