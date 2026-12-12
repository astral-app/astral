use astral_art::elf::Elf;
use astral_art::hooker_class::{Signature, build, hooker_descriptor, signature_shorty};
use astral_art::trampoline;

const HOOK: u64 = 0x1122_3344_5566_7788;

#[test]
fn an_arm64_trampoline_loads_the_hook_and_jumps_to_its_entry_point() {
    let code = trampoline::arm64(HOOK, 24);

    assert_eq!(code[..4], 0x5800_0060u32.to_le_bytes());
    assert_eq!(code[4..8], 0xf841_8010u32.to_le_bytes());
    assert_eq!(code[8..12], 0xd61f_0200u32.to_le_bytes());
    assert_eq!(code[12..], HOOK.to_le_bytes());
    assert!(code.len() <= trampoline::SIZE);
}

#[test]
fn an_x86_trampoline_loads_the_hook_and_returns_into_its_entry_point() {
    let code = trampoline::x86_64(HOOK, 24);

    assert_eq!(code[..2], [0x48, 0xbf]);
    assert_eq!(code[2..10], HOOK.to_le_bytes());
    assert_eq!(code[10..], [0xff, 0x77, 24, 0xc3]);
    assert!(code.len() <= trampoline::SIZE);
}

#[test]
fn an_instance_method_passes_its_receiver_first() {
    let signature = Signature::new("JLDI", false).expect("signature");

    assert_eq!(
        signature.descriptor(),
        "(Ljava/lang/Object;Ljava/lang/Object;DI)J"
    );
    assert_eq!(signature_shorty(&signature), "JLLDI");
}

#[test]
fn every_return_and_argument_kind_builds_a_hook_class() {
    let hooker = hooker_descriptor("app.astral.android.NativeHook");

    for returns in "VZBCSIJFDL".chars() {
        let shorty = format!("{returns}ZBCSIJFDLJJJJJJJJ");
        let signature = Signature::new(&shorty, true).expect("signature");
        let dex = build(&signature, &hooker, "callback").expect("dex");

        assert!(dex.starts_with(b"dex\n"));
    }
}

#[test]
fn a_method_without_a_return_type_has_no_signature() {
    assert!(Signature::new("", true).is_none());
}

#[test]
fn only_64_bit_elf_files_parse() {
    assert!(Elf::parse(b"\x7fELF\x01\x01").is_none());
    assert!(Elf::parse(b"dex\n039").is_none());
}
