use astral_tools::android_symbols;
use astral_tools::symbols::{arch_name, normalized_uuid, slices, symbolicate, uuid_for_arch};
use object::macho::CpuSubtype;

const UUID: &str = "EC5FDC5F-81F6-3F5F-924A-9A8E2EFFDBEF";

fn dwarf() -> Vec<u8> {
    std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/symbols/sample.dwarf"
    ))
    .expect("fixture")
}

#[test]
fn symbolication_matches_atos_for_the_fixture() {
    let data = dwarf();

    for (offset, want) in [
        (0x2d8, "sum_squares (in sample.dylib) (sample.c:7)"),
        (0x310, "sum_squares (in sample.dylib) (sample.c:10)"),
        (0x314, "sum_squares (in sample.dylib) (sample.c:0)"),
        (0x31c, "answer (in sample.dylib) (sample.c:13)"),
        (0x324, "answer (in sample.dylib) (sample.c:14)"),
    ] {
        assert_eq!(
            symbolicate(&data, "sample.dylib", "arm64", UUID, offset).as_deref(),
            Some(want),
            "0x{offset:x}"
        );
    }
}

#[test]
fn symbolication_refuses_another_binary_or_architecture() {
    let data = dwarf();
    assert_eq!(
        symbolicate(
            &data,
            "sample.dylib",
            "arm64",
            "1640a0d3-87b8-3de6-889e-8f93e8421044",
            0x2d8
        ),
        None
    );
    assert_eq!(
        symbolicate(&data, "sample.dylib", "arm64e", UUID, 0x2d8),
        None
    );
    assert_eq!(
        symbolicate(&data, "sample.dylib", "arm64", "ec5fdc5f", 0x2d8),
        None
    );
}

#[test]
fn the_dsym_reports_its_uuid_per_architecture() {
    let data = dwarf();
    let found = slices(&data);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].arch, "arm64");
    assert_eq!(uuid_for_arch(&data, "arm64"), normalized_uuid(UUID));
    assert_eq!(uuid_for_arch(&data, "x86_64"), None);
}

#[test]
fn uuids_and_architectures_normalise() {
    assert_eq!(
        normalized_uuid("6EFE1F29-6138-3B8A-A018-20B85C068476").as_deref(),
        Some("6efe1f2961383b8aa01820b85c068476")
    );
    assert_eq!(
        normalized_uuid("6EFE1F29-6138-3G8A-A018-20B85C068476"),
        None
    );
    assert_eq!(
        arch_name(object::macho::CPU_TYPE_ARM64, CpuSubtype(2)),
        "arm64e"
    );
    assert_eq!(
        arch_name(object::macho::CPU_TYPE_ARM64, CpuSubtype(0)),
        "arm64"
    );
    assert_eq!(
        arch_name(object::macho::CPU_TYPE_ARM64, CpuSubtype(0x8000_0002)),
        "arm64e"
    );
}

#[test]
fn android_reports_get_names_from_the_unstripped_library() {
    let library = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/symbols/sample.so"
    ))
    .expect("fixture");
    let build = "0e2798d6c6862e15f0265e889377cf4e09ba4bbd";
    let report = format!(
        "SIGSEGV at 0x0\nastral build id: {build}\n#00 libastral.so+0x171c\n#01 libastral.so+0x172c\n#02 libc.so+0x172c\n  pc 0000172c  /data/app/base.apk!libastral.so\n"
    );
    let named = android_symbols::symbolicate(&library, &report).expect("symbols");
    let lines: Vec<&str> = named.lines().collect();
    assert_eq!(
        lines[2..],
        [
            "#00 libastral.so+0x171c  answer (in libastral.so) (sample.c:13)",
            "#01 libastral.so+0x172c  answer (in libastral.so) (sample.c:14)",
            "#02 libc.so+0x172c",
            "  pc 0000172c  /data/app/base.apk!libastral.so  answer (in libastral.so) (sample.c:14)",
        ]
    );
    let other = report.replace(build, "1234");
    assert!(android_symbols::symbolicate(&library, &other).is_err());
}

fn without_debug_data(mut library: Vec<u8>) -> Vec<u8> {
    let marker = b"debug_";

    for start in 0..library.len() - marker.len() {
        if library[start..].starts_with(marker) {
            library[start] = b'x';
        }
    }

    library
}

#[test]
fn a_library_without_debug_data_still_names_its_functions() {
    let data = without_debug_data(dwarf());

    for (offset, want) in [
        (0x2d8, Some("sum_squares (in sample.dylib)")),
        (0x324, Some("answer (in sample.dylib)")),
        (0x10_0000, None),
    ] {
        assert_eq!(
            symbolicate(&data, "sample.dylib", "arm64", UUID, offset).as_deref(),
            want,
            "0x{offset:x}"
        );
    }

    let library = without_debug_data(
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/symbols/sample.so"
        ))
        .expect("fixture"),
    );
    assert_eq!(
        android_symbols::symbolicate(&library, "#00 libastral.so+0x171c\n").as_deref(),
        Ok("#00 libastral.so+0x171c  answer (in libastral.so)\n")
    );
}
