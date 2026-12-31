use astral_core::diagnostics::open_tables::{open, place};

const BASE: u64 = 0x1000;
const TABLES: u64 = 0x5000;
const READ_ONLY: u32 = 0x10;

fn name(text: &[u8]) -> [u8; 16] {
    let mut name = [0; 16];
    name[..text.len()].copy_from_slice(text);

    name
}

fn segment(text: &[u8], address: u64, flags: u32, sections: &[&[u8]]) -> Vec<u8> {
    let mut command = Vec::new();
    let size = 72 + sections.len() as u32 * 80;
    command.extend_from_slice(&0x19u32.to_le_bytes());
    command.extend_from_slice(&size.to_le_bytes());
    command.extend_from_slice(&name(text));

    for value in [address, 0x1000, address, 0x1000] {
        command.extend_from_slice(&value.to_le_bytes());
    }

    for value in [3, 3, sections.len() as u32, flags] {
        command.extend_from_slice(&value.to_le_bytes());
    }

    for section in sections {
        command.extend_from_slice(&name(section));
        command.extend_from_slice(&name(text));
        command.extend_from_slice(&[0; 48]);
    }

    command
}

fn image(segments: &[Vec<u8>]) -> Vec<u8> {
    let commands = segments.concat();
    let mut image = Vec::new();

    for value in [
        0xfeed_facf,
        0x0100_000c,
        0,
        6,
        segments.len() as u32,
        commands.len() as u32,
        0,
        0,
    ] {
        image.extend_from_slice(&value.to_le_bytes());
    }

    image.extend(commands);
    image.extend([0; 256]);

    image
}

fn phoenix() -> Vec<u8> {
    image(&[
        segment(b"__TEXT", BASE, 0, &[b"__text"]),
        segment(
            b"__DATA_CONST",
            TABLES,
            READ_ONLY,
            &[b"__const", b"__objc_classlist"],
        ),
        segment(b"__DATA", 0x9000, 0, &[b"__data"]),
    ])
}

fn count(data: &[u8], text: &[u8]) -> usize {
    data.windows(16)
        .filter(|window| *window == name(text))
        .count()
}

#[test]
fn an_opened_framework_keeps_its_tables_under_another_name() {
    let original = phoenix();
    let mut opened = original.clone();
    open(&mut opened).expect("open");

    assert_eq!(opened.len(), original.len());
    assert_eq!(count(&original, b"__DATA_CONST"), 3);
    assert_eq!(count(&opened, b"__DATA_CONST"), 0);
    assert_eq!(count(&opened, b"__DATA_ASTRAL"), 3);
    assert_eq!(place(&opened), Some(0x4000..0x5000));
}

#[test]
fn only_the_lock_flag_and_the_names_change() {
    let original = image(&[
        segment(b"__TEXT", BASE, 0, &[]),
        segment(b"__DATA_CONST", TABLES, READ_ONLY | 4, &[]),
    ]);
    let mut opened = original.clone();
    open(&mut opened).expect("open");
    let changed: Vec<usize> = (0..original.len())
        .filter(|&at| original[at] != opened[at])
        .collect();
    let command = 32 + 72;
    let flags = command + 68;

    assert_eq!(opened[flags], 4);
    assert!(
        changed
            .iter()
            .all(|at| (command + 8..command + 24).contains(at) || *at == flags)
    );
}

#[test]
fn a_framework_as_discord_ships_it_is_left_to_the_memory_search() {
    assert_eq!(place(&phoenix()), None);
}

#[test]
fn a_file_without_the_segment_stops_the_build() {
    assert!(open(&mut image(&[segment(b"__TEXT", BASE, 0, &[])])).is_err());
    assert!(open(&mut b"not a framework".to_vec()).is_err());

    let mut cut = phoenix();
    cut.truncate(120);
    assert!(open(&mut cut).is_err());
}

#[test]
fn the_locators_still_find_everything_in_an_opened_framework() {
    let Ok(path) = std::env::var("ASTRAL_PHOENIX_BINARY") else {
        return;
    };

    let data = std::fs::read(&path).expect("read phoenix binary");
    let mut opened = data.clone();
    open(&mut opened).expect("open");

    assert_eq!(
        astral_tools::phoenix::build_expiry_offset(&opened),
        astral_tools::phoenix::build_expiry_offset(&data)
    );
    assert_eq!(
        astral_tools::phoenix::access_gate_evaluators(&opened),
        astral_tools::phoenix::access_gate_evaluators(&data)
    );
    assert!(place(&opened).is_some());
}
