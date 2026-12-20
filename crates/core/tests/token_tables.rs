use astral_core::app::token_tables::locate::{Segment, decode, locate};
use astral_core::app::token_tables::slots::{SlotList, shipped};
use astral_core::app::token_tables::{resolve, write_tokens};

const LIST: &str = r##"
name = "test"
source = "test build"
themes = ["ash", "dark", "light", "onyx"]

[colors.ALPHA]
index = 0
ash = "#010203ff"
dark = "#040506ff"
light = "#f0f0f0ff"
onyx = "#000000ff"

[colors.BETA]
index = 1
ash = "#11121380"
dark = "#14151680"
light = "#e0e0e080"
onyx = "#10101080"
"##;

fn quad(color: [u8; 4]) -> Vec<u8> {
    color
        .iter()
        .flat_map(|channel| (f32::from(*channel) / 255.0).to_le_bytes())
        .collect()
}

struct Image {
    data: Vec<u8>,
    pointers: Vec<usize>,
}

fn image(list: &SlotList) -> Image {
    let mut data = Vec::new();
    for base in [1, 0, 3, 2] {
        for color in &list.colors[base] {
            data.extend(quad(*color));
        }
    }
    let start = data.as_ptr() as usize;
    let size = list.len() * 16;
    let pointers = vec![
        0,
        start + size,
        start,
        start + 3 * size,
        start + 2 * size,
        7,
        start + size,
    ];
    Image { data, pointers }
}

fn segments(image: &Image) -> Vec<Segment> {
    vec![
        Segment {
            start: image.data.as_ptr() as usize,
            len: image.data.len(),
            holds_pointers: false,
            protection: 1,
        },
        Segment {
            start: image.pointers.as_ptr() as usize,
            len: image.pointers.len() * 8,
            holds_pointers: true,
            protection: 1,
        },
    ]
}

#[test]
fn shipped_slot_lists_parse_with_every_slot_named() {
    let lists = shipped();
    assert_eq!(lists.len(), 2);
    for list in lists {
        assert!(list.len() > 400, "{} has {} slots", list.source, list.len());
        assert!(list.names.iter().all(|name| !name.is_empty()));
    }
}

#[test]
fn finds_every_table_and_every_pointer_into_them() {
    let list = SlotList::parse(LIST).unwrap();
    let image = image(&list);
    let start = image.data.as_ptr() as usize;
    let found = locate(&segments(&image), std::slice::from_ref(&list)).unwrap();
    assert_eq!(found.tables, [start + 32, start, start + 96, start + 64]);
    assert_eq!(found.region, start..start + 128);
    let base = image.pointers.as_ptr() as usize;
    assert_eq!(
        found.references,
        vec![base + 8, base + 16, base + 24, base + 32, base + 48]
    );
}

#[test]
fn refuses_a_build_whose_tables_do_not_match_the_slot_list() {
    let list = SlotList::parse(LIST).unwrap();
    let mut image = image(&list);
    image.data[23] ^= 0x40;
    let error = locate(&segments(&image), std::slice::from_ref(&list)).unwrap_err();
    assert!(error.contains("2 slots"), "{error}");
}

#[test]
fn writes_tokens_to_one_base_or_all() {
    let list = SlotList::parse(LIST).unwrap();
    let image = image(&list);
    let found = locate(&segments(&image), std::slice::from_ref(&list)).unwrap();
    let tokens = resolve(
        &list,
        &[
            ("BETA".to_owned(), None, [255, 0, 0, 255]),
            (
                "ALPHA".to_owned(),
                Some("light".to_owned()),
                [0, 255, 0, 128],
            ),
            ("MISSING".to_owned(), None, [1, 1, 1, 1]),
        ],
    );
    assert_eq!(tokens.len(), 2);
    let mut buffer = image.data.clone();
    write_tokens(&mut buffer, found.tables, found.region.start, &tokens);
    let at = |table: usize, slot: usize| {
        let offset = table - found.region.start + slot * 16;
        decode(&buffer[offset..offset + 16]).unwrap()
    };
    for table in found.tables {
        assert_eq!(at(table, 1), [255, 0, 0, 255]);
    }
    assert_eq!(at(found.tables[2], 0), [0, 255, 0, 128]);
    assert_eq!(at(found.tables[1], 0), [4, 5, 6, 255]);
}
