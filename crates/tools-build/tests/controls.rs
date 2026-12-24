use std::collections::BTreeSet;

use astral_tools_build::controls::named_controls;
use astral_tools_build::used_controls::{held, lost, used_in};

const HEADER: usize = 32;
const SEGMENT: usize = 72;
const SEGMENT_64: u32 = 0x19;
const STRINGS: usize = 256;

fn put(image: &mut [u8], offset: usize, bytes: &[u8]) {
    image[offset..offset + bytes.len()].copy_from_slice(bytes);
}

fn image(text: &[u8], slices: &[(usize, usize)]) -> Vec<u8> {
    let table = (STRINGS + text.len()).next_multiple_of(8);
    let size = table + slices.len() * 16 + 16;
    let mut image = vec![0; size];
    put(&mut image, 16, &1u32.to_le_bytes());
    put(&mut image, HEADER, &SEGMENT_64.to_le_bytes());
    put(&mut image, HEADER + 4, &(SEGMENT as u32).to_le_bytes());
    put(&mut image, HEADER + 32, &(size as u64).to_le_bytes());
    put(&mut image, HEADER + 48, &(size as u64).to_le_bytes());
    put(&mut image, STRINGS, text);

    for (index, (start, length)) in slices.iter().enumerate() {
        let entry = table + index * 16;
        put(&mut image, entry, &((STRINGS + start) as u64).to_le_bytes());
        put(&mut image, entry + 8, &(*length as u64).to_le_bytes());
    }

    image
}

fn names(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn finds_names_kept_as_plain_format_text() {
    let text = b"message.content:{}upload:{}dm.row:navigation.channel:{}/{}xyz";
    let found = named_controls(&image(text, &[(0, 18), (18, 9), (27, 7), (34, 24)]));

    assert_eq!(
        found,
        ["dm.row:", "message.content:", "navigation.channel:"]
    );
}

#[test]
fn finds_names_in_compiled_format_templates() {
    let found = named_controls(&image(b"\x10message.content:\xc0\0crates", &[]));

    assert_eq!(found, ["message.content:"]);
}

#[test]
fn reads_the_names_addons_and_astral_use() {
    let used = used_in(
        r#"astral.ui.insert('message.content:', draw) local file = 'main.lua' find("dm.call") b"nav.back" 'guild.action:server_boosts'"#,
    );

    assert_eq!(
        used,
        names(&["dm.call", "guild.action:", "message.content:"])
    );
}

#[test]
fn only_a_used_name_the_last_build_had_is_lost() {
    let used = names(&["dm.call", "message.author:", "message.create"]);
    let before = ["dm.call", "message.author:", "threads.row:"].map(str::to_owned);
    let now = held(b"..message.author:..", &used);

    assert_eq!(now, ["message.author:"]);
    assert_eq!(lost(&before, &used, &now), ["dm.call"]);
    assert!(lost(&[], &used, &now).is_empty());
}
