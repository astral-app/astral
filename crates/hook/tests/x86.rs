use astral_hook::x86::{PATCH_BYTES, patch, relocate};
use iced_x86::{Decoder, DecoderOptions};

const FROM: u64 = 0x7f00_0000_1000;

#[test]
fn rip_relative_operands_keep_their_absolute_target() {
    let code = [
        0x48, 0x8b, 0x05, 0x10, 0x00, 0x00, 0x00, 0x48, 0x89, 0xc3, 0x48, 0x83, 0xc0, 0x08, 0xc3,
        0x90, 0x90, 0x90,
    ];
    let to = FROM + 0x4000_0000;
    let relocated = relocate(&code, FROM, to).expect("relocate");

    assert_eq!(relocated.overwritten, 14);

    let mut decoder = Decoder::with_ip(64, &relocated.code, to, DecoderOptions::NONE);
    let first = decoder.decode();
    assert_eq!(first.ip_rel_memory_address(), FROM + 7 + 0x10);

    let tail = &relocated.code[relocated.code.len() - 8..];
    assert_eq!(
        u64::from_le_bytes(tail.try_into().expect("tail")),
        FROM + 14
    );
}

#[test]
fn short_functions_are_refused() {
    let code = [
        0x31, 0xc0, 0xc3, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90,
        0x90,
    ];

    assert!(relocate(&code, FROM, FROM + 0x1000).is_err());
}

#[test]
fn patch_jumps_to_the_replacement_and_pads_with_breakpoints() {
    let bytes = patch(0xdead_beef, 16);

    assert_eq!(&bytes[..6], &[0xff, 0x25, 0, 0, 0, 0]);
    assert_eq!(
        u64::from_le_bytes(bytes[6..PATCH_BYTES].try_into().expect("target")),
        0xdead_beef
    );
    assert_eq!(&bytes[PATCH_BYTES..], &[0xcc, 0xcc]);
}

#[test]
fn an_address_from_the_lower_instruction_pointer_is_refused() {
    let enqueue = [0x67, 0xf3, 0x0f, 0x38, 0xf8, 0x15, 0x00, 0x02, 0xaa, 0xaa];
    let mut code = enqueue.to_vec();
    code.extend([0x90; 16]);

    assert!(relocate(&code, 0x1000, 0x2000).is_err());
}
