use astral_tools::phoenix_palette::{
    Reference, Rgba, Themes, aligned_tables, android_output, carried_names, extract, read_previous,
    render, tables,
};

fn encoded(colors: &[Rgba]) -> Vec<u8> {
    colors
        .iter()
        .flat_map(|color| {
            color
                .iter()
                .flat_map(|channel| (f32::from(*channel) / 255.0).to_le_bytes())
        })
        .collect()
}

fn palette(size: usize, seed: u8) -> Vec<Rgba> {
    (0..size)
        .map(|index| {
            let value = (index as u8).wrapping_mul(7).wrapping_add(seed);
            [value, value.wrapping_add(31), value.wrapping_add(97), 255]
        })
        .collect()
}

fn reference(names: &[String], dark: &[Rgba], light: &[Rgba]) -> Reference {
    let mut themes = Themes::new();
    themes.insert("dark".into(), dark.to_vec());
    themes.insert("light".into(), light.to_vec());

    Reference {
        names: names.to_vec(),
        themes,
    }
}

#[test]
fn tables_are_found_between_other_data_and_deduplicated() {
    let (dark, light) = (palette(240, 3), palette(240, 101));
    let mut binary = vec![0u8; 4096];
    binary.extend_from_slice(b"some code bytes!");
    for table in [&dark, &light, &dark, &light, &dark] {
        binary.extend(encoded(table));
    }
    binary.extend(std::iter::repeat_n(0xffu8, 64));

    let blocks = tables(&binary, 240).unwrap();
    let names: Vec<String> = (0..240).map(|index| format!("TOKEN_{index:03}")).collect();
    let extracted = extract(&blocks, &reference(&names, &dark, &light)).unwrap();

    assert_eq!(blocks.iter().filter(|block| **block == dark).count(), 1);
    assert_eq!(extracted.themes.len(), 2);
    assert_eq!(extracted.themes["dark"], dark);
    assert_eq!(extracted.themes["light"], light);
}

#[test]
fn leading_colours_do_not_shift_the_tables() {
    let (dark, light) = (palette(239, 3), palette(239, 101));
    let names: Vec<String> = (0..239).map(|index| format!("TOKEN_{index:03}")).collect();
    let mut binary = vec![0u8; 4096];
    binary.extend(encoded(&[
        [1, 2, 3, 255],
        [4, 5, 6, 255],
        [7, 8, 9, 255],
        [10, 11, 12, 255],
    ]));
    for table in [&dark, &light, &dark, &light] {
        binary.extend(encoded(table));
    }
    binary.extend(std::iter::repeat_n(0xffu8, 64));

    let blocks = aligned_tables(&binary, &reference(&names, &dark, &light)).unwrap();

    assert!(blocks.contains(&dark));
    assert!(blocks.contains(&light));
}

#[test]
fn names_carry_over_and_inserted_tokens_stay_unnamed() {
    let names: Vec<String> = ["ALPHA", "BRAVO", "CHARLIE", "DELTA"]
        .map(String::from)
        .to_vec();
    let pairs = [(0, 0), (1, 1), (2, 4), (3, 5)];

    assert_eq!(
        carried_names(&names, &pairs, 6),
        [
            "ALPHA",
            "BRAVO",
            "UNNAMED_2",
            "UNNAMED_3",
            "CHARLIE",
            "DELTA"
        ]
    );
}

#[test]
fn a_changed_value_keeps_its_name() {
    let names: Vec<String> = (0..240).map(|index| format!("TOKEN_{index:03}")).collect();
    let (dark, light) = (palette(240, 3), palette(240, 101));
    let mut shipped_dark = dark.clone();
    shipped_dark[10] = [1, 2, 3, 4];

    let extracted = extract(
        &[shipped_dark, light.clone()],
        &reference(&names, &dark, &light),
    )
    .unwrap();

    assert_eq!(extracted.names, names);
    assert_eq!(extracted.unnamed, 0);
    assert_eq!(extracted.themes["dark"][10], [1, 2, 3, 4]);
}

#[test]
fn a_rendered_palette_reads_back_as_the_next_reference() {
    let names: Vec<String> = (0..240).map(|index| format!("TOKEN_{index:03}")).collect();
    let (dark, light) = (palette(240, 3), palette(240, 101));
    let extracted = extract(
        &[dark.clone(), light.clone()],
        &reference(&names, &dark, &light),
    )
    .unwrap();
    let previous = read_previous(&render(&extracted, "test")).unwrap();

    assert_eq!(previous.names, names);
    assert_eq!(previous.themes["dark"], dark);
    assert_eq!(previous.themes["light"], light);
}

#[test]
fn unnamed_slots_take_their_own_index_when_shifted() {
    let names: Vec<String> = ["ALPHA", "UNNAMED_1", "BRAVO"].map(String::from).to_vec();
    let pairs = [(0, 0), (1, 2), (2, 3)];

    assert_eq!(
        carried_names(&names, &pairs, 4),
        ["ALPHA", "UNNAMED_1", "UNNAMED_2", "BRAVO"]
    );
}

#[test]
fn android_tokens_sit_beside_the_ios_file() {
    assert_eq!(
        android_output(std::path::Path::new("docs/palettes/phoenix-tokens.toml")),
        std::path::Path::new("docs/palettes/phoenix-tokens-android.toml")
    );
}
