use astral_tools::proto_fixture::sanitize;

fn varint(output: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        output.push((value as u8) | 0x80);
        value >>= 7;
    }
    output.push(value as u8);
}

fn bytes_field(output: &mut Vec<u8>, number: u64, payload: &[u8]) {
    varint(output, number << 3 | 2);
    varint(output, payload.len() as u64);
    output.extend_from_slice(payload);
}

fn varint_field(output: &mut Vec<u8>, number: u64, value: u64) {
    varint(output, number << 3);
    varint(output, value);
}

fn fixed64_field(output: &mut Vec<u8>, number: u64, value: u64) {
    varint(output, number << 3 | 1);
    output.extend_from_slice(&value.to_le_bytes());
}

const USER: u64 = 81_384_788_765_712_384;
const GUILD: u64 = 1_168_029_396_284_715_029;

fn captured() -> Vec<u8> {
    let mut status = Vec::new();
    bytes_field(&mut status, 1, "out walking the dog".as_bytes());
    varint_field(&mut status, 2, 3);
    let mut folder = Vec::new();
    fixed64_field(&mut folder, 1, GUILD);
    varint_field(&mut folder, 2, USER);
    let mut message = Vec::new();
    bytes_field(&mut message, 11, &status);
    bytes_field(&mut message, 14, &folder);
    varint_field(&mut message, 3, 1);
    message
}

#[test]
fn sanitizing_blanks_text_and_remaps_snowflakes_but_keeps_small_values() {
    let sanitized = sanitize(&captured()).expect("sanitizes");

    let mut status = Vec::new();
    bytes_field(&mut status, 1, &[b'x'; 19]);
    varint_field(&mut status, 2, 3);
    let mut folder = Vec::new();
    fixed64_field(&mut folder, 1, 1_100_000_000_000_000_000);
    varint_field(&mut folder, 2, 1_100_000_000_000_000_001);
    let mut expected = Vec::new();
    bytes_field(&mut expected, 11, &status);
    bytes_field(&mut expected, 14, &folder);
    varint_field(&mut expected, 3, 1);

    assert_eq!(sanitized, expected);
}

#[test]
fn the_same_snowflake_maps_to_the_same_stand_in() {
    let mut message = Vec::new();
    varint_field(&mut message, 1, USER);
    varint_field(&mut message, 2, USER);
    let mut expected = Vec::new();
    varint_field(&mut expected, 1, 1_100_000_000_000_000_000);
    varint_field(&mut expected, 2, 1_100_000_000_000_000_000);

    assert_eq!(sanitize(&message).expect("sanitizes"), expected);
}

#[test]
fn bytes_that_are_not_protobuf_are_refused() {
    assert!(sanitize(&[0x07]).is_err());
}
