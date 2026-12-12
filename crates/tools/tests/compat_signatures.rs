use std::collections::BTreeMap;

use astral_core::diagnostics::locate::PATTERNS;
use astral_tools::compat::{self, CompatResult, expiring_signatures, signature_reviews};

#[test]
fn every_signature_has_a_review_window() {
    let reviews = signature_reviews();

    for pattern in PATTERNS {
        let review = reviews
            .get(pattern.name)
            .unwrap_or_else(|| panic!("{} has no entry in compat-signatures.toml", pattern.name));
        assert!(review.expires > review.verified, "{}", pattern.name);
    }
}

fn matched(names: &[&str]) -> BTreeMap<String, usize> {
    names.iter().map(|name| ((*name).to_owned(), 1)).collect()
}

#[test]
fn signatures_expire_at_their_review_build() {
    let reviews = signature_reviews();
    let (name, review) = reviews.iter().next().expect("a signature");
    let patterns = matched(&[name, "unlisted signature"]);

    let before = (review.expires - 1).to_string();
    assert_eq!(
        expiring_signatures(&before, &patterns),
        ["unlisted signature"]
    );

    let due = review.expires.to_string();
    let expiring = expiring_signatures(&due, &patterns);
    assert!(expiring.contains(name), "{expiring:?}");

    assert!(expiring_signatures("unknown", &patterns).is_empty());
}

#[test]
fn the_report_names_signatures_due_for_review() {
    let result = CompatResult {
        phoenix: true,
        supported: true,
        build: "999999".into(),
        expiring: vec!["unlisted signature".into()],
        ..CompatResult::default()
    };

    let report = compat::report(&result, None);

    assert!(
        report.contains("unlisted signature: never reviewed"),
        "{report}"
    );
}

const MAGIC_64: u32 = 0xfeed_facf;
const HEADER_64: usize = 32;
const SYMTAB: u32 = 2;
const SYMTAB_COMMAND: usize = 24;
const NLIST_64: usize = 16;
const EXTERNAL_IN_SECTION: u8 = 0x0f;
const LOCAL_IN_SECTION: u8 = 0x0e;
const EXTERNAL_UNDEFINED: u8 = 0x01;

fn push_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn symbol_image(symbols: &[(&str, u8)]) -> Vec<u8> {
    let mut strings = vec![0u8];
    let mut entries = Vec::new();

    for (name, kind) in symbols {
        let offset = strings.len() as u32;
        strings.extend_from_slice(name.as_bytes());
        strings.push(0);
        push_u32(&mut entries, offset);
        entries.extend_from_slice(&[*kind, 1, 0, 0]);
        entries.extend_from_slice(&0u64.to_le_bytes());
    }

    let symbols_at = HEADER_64 + SYMTAB_COMMAND;
    let strings_at = symbols_at + symbols.len() * NLIST_64;
    let mut image = Vec::new();

    for value in [
        MAGIC_64,
        astral_tools::macho::CPU_ARM64,
        0,
        astral_tools::macho::TYPE_DYLIB,
        1,
        SYMTAB_COMMAND as u32,
        0,
        0,
    ] {
        push_u32(&mut image, value);
    }

    for value in [
        SYMTAB,
        SYMTAB_COMMAND as u32,
        symbols_at as u32,
        symbols.len() as u32,
        strings_at as u32,
        strings.len() as u32,
    ] {
        push_u32(&mut image, value);
    }

    image.extend_from_slice(&entries);
    image.extend_from_slice(&strings);
    image
}

#[test]
fn exported_symbols_are_external_defined_symbols_in_order() {
    let image = symbol_image(&[
        ("_zeta", EXTERNAL_IN_SECTION),
        ("_hidden", LOCAL_IN_SECTION),
        ("_imported", EXTERNAL_UNDEFINED),
        ("_alpha", EXTERNAL_IN_SECTION),
    ]);

    assert_eq!(
        astral_tools::macho::exported_symbols(&image),
        ["_alpha", "_zeta"]
    );
    assert!(astral_tools::macho::exported_symbols(b"not a mach-o").is_empty());
}

#[test]
fn the_seam_diff_lists_added_and_removed_exports() {
    let baseline = CompatResult {
        exports: vec!["_kept".into(), "_old".into()],
        ..CompatResult::default()
    };
    let result = CompatResult {
        exports: vec!["_kept".into(), "_new".into()],
        ..CompatResult::default()
    };

    let diff = compat::seam_diff(&result, &baseline);

    assert!(diff.contains("Phoenix exports added: `_new`"), "{diff}");
    assert!(diff.contains("Phoenix exports removed: `_old`"), "{diff}");
    assert!(compat::seam_diff(&result, &CompatResult::default()).is_empty());
}

#[test]
fn reviewing_moves_only_signatures_that_matched_once() {
    let reviews = BTreeMap::from([
        (
            "kept".to_owned(),
            compat::SignatureReview {
                verified: 100,
                expires: 300,
            },
        ),
        (
            "ambiguous".to_owned(),
            compat::SignatureReview {
                verified: 100,
                expires: 300,
            },
        ),
    ]);
    let patterns = BTreeMap::from([
        ("kept".to_owned(), 1),
        ("ambiguous".to_owned(), 2),
        ("new".to_owned(), 1),
    ]);
    let updated = compat::reviewed_signatures(&reviews, "250", &patterns);

    assert_eq!(
        (updated["kept"].verified, updated["kept"].expires),
        (250, 450)
    );
    assert_eq!(updated["ambiguous"].verified, 100);
    assert_eq!(updated["new"].verified, 250);
    assert!(updated["new"].expires > 250);
    assert_eq!(
        compat::reviewed_signatures(&reviews, "50", &patterns)["kept"].verified,
        100
    );
}

#[test]
fn seam_diff_names_changed_struct_layouts() {
    let before = CompatResult {
        structs: vec![
            "id,name,topic".into(),
            "alpha,beta".into(),
            "gone,away".into(),
        ],
        ..CompatResult::default()
    };
    let after = CompatResult {
        structs: vec![
            "id,name,topic,nsfw".into(),
            "alpha,beta".into(),
            "fresh,one".into(),
        ],
        ..CompatResult::default()
    };
    let changes = compat::struct_changes(&after, &before);

    assert_eq!(
        changes,
        [
            "Struct `id, name, topic`: added `nsfw`",
            "1 struct layouts are gone",
            "1 new struct layouts",
        ]
    );
    assert!(compat::struct_changes(&after, &CompatResult::default()).is_empty());
}
