use std::collections::BTreeMap;

use astral_discord::protobuf::{set_varint_path_created, varint_at_path};
use prost::bytes::Buf;
use prost::encoding::{WireType, decode_key, decode_varint};

const MAX_DEPTH: usize = 8;
const WRITTEN: u64 = 0x5a5a;

enum Reference<'a> {
    Varint(u64),
    Message(&'a [u8]),
    Other,
}

fn reference_fields(mut bytes: &[u8]) -> Option<Vec<(u32, Reference<'_>)>> {
    let mut fields = Vec::new();

    while bytes.has_remaining() {
        let (number, wire) = decode_key(&mut bytes).ok()?;
        let value = match wire {
            WireType::Varint => Reference::Varint(decode_varint(&mut bytes).ok()?),
            WireType::LengthDelimited => {
                let length = usize::try_from(decode_varint(&mut bytes).ok()?).ok()?;
                let payload = bytes.get(..length)?;
                bytes.advance(length);
                Reference::Message(payload)
            }
            WireType::SixtyFourBit if bytes.remaining() >= 8 => {
                bytes.advance(8);
                Reference::Other
            }
            WireType::ThirtyTwoBit if bytes.remaining() >= 4 => {
                bytes.advance(4);
                Reference::Other
            }
            _ => return None,
        };
        fields.push((number, value));
    }

    Some(fields)
}

fn singular_numbers(fields: &[(u32, Reference<'_>)]) -> BTreeMap<u32, usize> {
    let mut counts = BTreeMap::new();
    for (number, _) in fields {
        *counts.entry(*number).or_insert(0) += 1;
    }
    counts
}

fn collect_leaves(bytes: &[u8], path: &mut Vec<u32>, leaves: &mut BTreeMap<Vec<u32>, u64>) {
    let Some(fields) = reference_fields(bytes) else {
        return;
    };
    let counts = singular_numbers(&fields);

    for (number, value) in fields {
        if counts[&number] != 1 {
            continue;
        }

        path.push(number);
        match value {
            Reference::Varint(value) => {
                leaves.insert(path.clone(), value);
            }
            Reference::Message(payload) if path.len() < MAX_DEPTH => {
                collect_leaves(payload, path, leaves);
            }
            _ => {}
        }
        path.pop();
    }
}

fn leaves(bytes: &[u8]) -> BTreeMap<Vec<u32>, u64> {
    let mut leaves = BTreeMap::new();
    collect_leaves(bytes, &mut Vec::new(), &mut leaves);
    leaves
}

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn fixtures() -> [(&'static str, Vec<u8>); 2] {
    [
        ("preloaded", fixture("preloaded-settings.pb")),
        ("frecency", fixture("frecency-settings.pb")),
    ]
}

#[test]
fn captured_settings_parse_as_protobuf_end_to_end() {
    let mut total = 0;

    for (name, bytes) in fixtures() {
        let fields = reference_fields(&bytes).unwrap_or_else(|| panic!("{name} parses"));
        assert!(!fields.is_empty(), "{name} has fields");
        total += leaves(&bytes).len();
    }

    assert!(total > 50, "only {total} varint leaves to compare");
}

#[test]
fn reads_agree_with_the_reference_decoder_on_every_varint_leaf() {
    for (name, bytes) in fixtures() {
        for (path, expected) in leaves(&bytes) {
            assert_eq!(
                varint_at_path(&bytes, &path),
                Some(expected),
                "{name} {path:?}"
            );
        }
    }
}

#[test]
fn writes_change_only_their_leaf_under_the_reference_decoder() {
    for (name, bytes) in fixtures() {
        let before = leaves(&bytes);

        for path in before.keys().filter(|path| path.len() > 1) {
            let (written, changed, found) = set_varint_path_created(&bytes, path, WRITTEN)
                .unwrap_or_else(|| panic!("{name} {path:?} writes"));
            assert!(found, "{name} {path:?} found");

            let mut after = leaves(&written);
            assert_eq!(after.remove(path), Some(WRITTEN), "{name} {path:?} written");
            let mut expected = before.clone();
            expected.remove(path);
            assert_eq!(after, expected, "{name} {path:?} left the rest alone");
            assert_eq!(
                changed,
                before[path] != WRITTEN,
                "{name} {path:?} reports a change"
            );
        }
    }
}
