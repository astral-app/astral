use astral_tools::icon_match::{ShapeHash, distance, ranked, shape_hash};
use resvg::tiny_skia::{Pixmap, PixmapPaint, Transform};

fn icon(name: &str) -> Pixmap {
    let path = astral_tools::repo::path(&["apps", "web", "public", "discord-icons", name]);
    Pixmap::decode_png(&std::fs::read(path).expect("icon file")).expect("png")
}

fn hashed(pixmap: &Pixmap) -> ShapeHash {
    shape_hash(pixmap).expect("visible pixels")
}

fn restyled(source: &Pixmap) -> Pixmap {
    let padding = 20.0;
    let mut target =
        Pixmap::new(source.width() * 2 + 40, source.height() * 2 + 40).expect("pixmap");
    target.draw_pixmap(
        0,
        0,
        source.as_ref(),
        &PixmapPaint::default(),
        Transform::from_row(2.0, 0.0, 0.0, 2.0, padding, padding),
        None,
    );

    target
}

#[test]
fn a_recoloured_enlarged_icon_matches_its_original_first() {
    let names = [
        "ic_mana_bell.png",
        "ic_mana_trash.png",
        "ic_mana_folder.png",
    ];
    let candidates: Vec<(String, ShapeHash)> = names
        .iter()
        .map(|name| (name.to_string(), hashed(&icon(name))))
        .collect();

    for name in names {
        let ranking = ranked(&hashed(&restyled(&icon(name))), &candidates);
        assert_eq!(ranking[0].0, name, "{ranking:?}");
    }
}

#[test]
fn identical_shapes_have_no_distance() {
    let bell = hashed(&icon("ic_mana_bell.png"));
    assert_eq!(distance(&bell, &bell), 0);
    assert!(shape_hash(&Pixmap::new(8, 8).expect("pixmap")).is_none());
}
