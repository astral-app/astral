use crate::support;

use astral_tools::apk_slim;

use support::{read_zip, temporary, write_zip};

#[test]
fn a_slim_apk_keeps_only_what_phoenix_loads() {
    let directory = temporary("apk-slim");
    let apk = directory.0.join("base.apk");
    write_zip(
        &apk,
        &[
            ("AndroidManifest.xml", b"manifest".to_vec()),
            ("assets/index.android.bundle", b"bundle".to_vec()),
            ("assets/index.android.bundle.patch", b"patch".to_vec()),
            ("lib/arm64-v8a/libreanimated.so", b"elf".to_vec()),
            ("lib/arm64-v8a/libtimezone-hermes-fix.so", b"elf".to_vec()),
            ("lib/arm64-v8a/libdiscord.so", b"elf".to_vec()),
            ("lib/arm64-v8a/libhermesvm.so", b"elf".to_vec()),
            ("lib/arm64-v8a/libreact_codegen_rnsvg.so", b"elf".to_vec()),
            ("lib/arm64-v8a/libreactnative.so", b"elf".to_vec()),
        ],
    );

    let slimmed = apk_slim::slim(&apk).expect("slim");

    let kept = read_zip(&apk);
    assert_eq!(slimmed.dropped, 6);
    assert!(kept["assets/index.android.bundle"].is_empty());
    assert!(kept["assets/index.android.bundle.patch"].is_empty());
    assert!(!kept.contains_key("lib/arm64-v8a/libreanimated.so"));
    assert!(!kept.contains_key("lib/arm64-v8a/libtimezone-hermes-fix.so"));
    assert_eq!(kept["lib/arm64-v8a/libdiscord.so"], b"elf");
    assert!(kept["lib/arm64-v8a/libhermesvm.so"].starts_with(b"\x7fELF"));
    assert!(!kept.contains_key("lib/arm64-v8a/libreact_codegen_rnsvg.so"));
    assert_eq!(kept["lib/arm64-v8a/libreactnative.so"], b"elf");
    assert_eq!(kept["AndroidManifest.xml"], b"manifest");
}
