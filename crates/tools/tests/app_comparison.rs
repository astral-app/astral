use std::io::Cursor;
use std::path::Path;

use astral_core::app::ipa_recipe::{Recipe, signed_message};

use astral_signed_app::{
    Change, Comparing, Comparison, PartialFile, Step, compare_step, release_key, signed_recipe,
};

use astral_tools::ipa_groups::{GROUP_REMAP_FRAMEWORK, GROUP_REMAP_INSTALL, add_group_remap};
use astral_tools::ipa_inject::sign_ad_hoc;
use astral_tools::{ipa_recipe, macho};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signer, SigningKey};

use plist::Value;

use crate::support::{plist, temporary, write_zip};

const APP: &str = "Payload/Discord.app/";
const LIBRARY: &str = "Frameworks/astral.dylib";
const RELEASED: &[u8] = include_bytes!("fixtures/signed/released.dylib");
const BY_CODESIGN: &[u8] = include_bytes!("fixtures/signed/by-codesign.dylib");
const BY_LDID: &[u8] = include_bytes!("fixtures/signed/by-ldid.dylib");
const CODE: usize = 0x4000;
const HEADER: usize = 32;
const COMMAND_COUNT: usize = 16;
const CODE_SIGNATURE: usize = 0x1d;
const BLOCK: usize = 4 << 20;

type Files = Vec<(&'static str, Vec<u8>)>;

fn noise(length: usize) -> Vec<u8> {
    let mut state = 1_u32;

    (0..length)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect()
}

fn info(identifier: &str, executable: &str) -> Vec<u8> {
    plist(&[
        ("CFBundleIdentifier", Value::String(identifier.into())),
        ("CFBundleExecutable", Value::String(executable.into())),
        ("CFBundleVersion", Value::String("128741".into())),
    ])
}

fn app(library: &[u8]) -> Files {
    vec![
        ("Info.plist", info("com.hammerandchisel.discord", "Discord")),
        (LIBRARY, library.to_vec()),
        ("Assets.car", noise(9 << 20)),
        ("PlugIns/Share.appex/Share", RELEASED.to_vec()),
        (
            "PlugIns/Share.appex/Info.plist",
            info("com.hammerandchisel.discord.Share", "Share"),
        ),
    ]
}

fn resigned(library: &[u8]) -> Files {
    let mut files = app(library);
    files[0].1 = info("com.example.discord", "Discord");
    files[3].1 = BY_LDID.to_vec();
    files.extend([
        ("_CodeSignature/CodeResources", b"hashes".to_vec()),
        ("embedded.mobileprovision", b"profile".to_vec()),
        (
            "PlugIns/Share.appex/_CodeSignature/CodeResources",
            b"hashes".to_vec(),
        ),
        (
            "PlugIns/Share.appex/embedded.mobileprovision",
            b"profile".to_vec(),
        ),
    ]);

    files
}

fn write(path: &Path, files: &Files) {
    let named: Vec<(String, Vec<u8>)> = files
        .iter()
        .map(|(name, data)| (format!("{APP}{name}"), data.clone()))
        .collect();
    let entries: Vec<(&str, Vec<u8>)> = named
        .iter()
        .map(|(name, data)| (name.as_str(), data.clone()))
        .collect();
    write_zip(path, &entries);
}

fn compared(name: &str, files: &Files) -> Comparison {
    compared_with(name, &app(RELEASED), files)
}

fn compared_with(name: &str, release: &Files, files: &Files) -> Comparison {
    let directory = temporary(name);
    let [released, signed] = ["astral-1.0.0.ipa", "signed.ipa"].map(|file| directory.0.join(file));
    write(&released, release);
    write(&signed, files);
    let recipe = ipa_recipe::describe(&released).expect("recipe");
    assert!(recipe.entries.iter().any(|entry| entry.code.is_some()));

    Comparing::with(vec![recipe])
        .go_on(std::fs::File::open(signed).expect("signed app"))
        .expect("comparison")
}

fn library_change(how: &str) -> Vec<Change> {
    vec![Change {
        file: LIBRARY.into(),
        how: vec![how.into()],
    }]
}

#[test]
fn an_app_signed_again_by_any_tool_is_the_release() {
    for (name, library) in [("codesign", BY_CODESIGN), ("ldid", BY_LDID)] {
        let comparison = compared(name, &resigned(library));
        assert_eq!(comparison, Comparison::default(), "{name}");
        assert!(comparison.is_only_signed_again());
    }
}

fn with_signature_last(library: &[u8]) -> Vec<u8> {
    let word = |offset: usize| {
        u32::from_le_bytes(library[offset..offset + 4].try_into().expect("word")) as usize
    };

    let mut offset = HEADER;
    let mut loads = Vec::new();

    for _ in 0..word(COMMAND_COUNT) {
        let size = word(offset + 4);
        loads.push((
            word(offset) == CODE_SIGNATURE,
            &library[offset..offset + size],
        ));
        offset += size;
    }

    loads.sort_by_key(|(is_signature, _)| *is_signature);
    let ordered: Vec<&[u8]> = loads.into_iter().map(|(_, load)| load).collect();
    let mut moved = library.to_vec();
    moved[HEADER..offset].copy_from_slice(&ordered.concat());

    moved
}

#[test]
fn a_signer_may_put_its_load_command_last() {
    let library = macho::add_weak_dylib(RELEASED, "@rpath/Extra.dylib").expect("load command");
    let library = sign_ad_hoc(&library, None).expect("signed");
    let moved = with_signature_last(&library);
    assert_ne!(moved, library);

    let comparison = compared_with("comparison-order", &app(&library), &resigned(&moved));
    assert_eq!(comparison, Comparison::default());
}

#[test]
fn everything_that_loads_the_group_library_can_be_compared() {
    let directory = temporary("comparison-groups");
    let [ipa, library] = ["astral-1.0.0.ipa", "groups.dylib"].map(|file| directory.0.join(file));
    write(&ipa, &app(RELEASED));
    let groups = macho::add_weak_dylib(RELEASED, GROUP_REMAP_INSTALL).expect("load command");
    std::fs::write(&library, groups).expect("library");
    add_group_remap(&ipa, &library, sign_ad_hoc).expect("wired");
    let recipe = ipa_recipe::describe(&ipa).expect("recipe");

    for file in [GROUP_REMAP_FRAMEWORK, "PlugIns/Share.appex/Share"] {
        let entry = recipe
            .entries
            .iter()
            .find(|entry| recipe.relative(entry) == Some(file))
            .expect("program");
        assert!(entry.code.is_some(), "{file}");
    }
}

#[test]
fn one_changed_byte_of_code_is_named() {
    let mut library = BY_LDID.to_vec();
    library[CODE] ^= 1;

    assert_eq!(
        compared("comparison-code", &resigned(&library)).changed,
        library_change("its code changed")
    );
}

#[test]
fn an_added_library_and_what_loads_it_are_named() {
    let library = macho::add_weak_dylib(BY_LDID, "@rpath/Extra.dylib").expect("load command");
    let mut files = resigned(&library);
    files.push(("Frameworks/Extra.dylib", BY_LDID.to_vec()));
    let comparison = compared("comparison-library", &files);

    assert_eq!(
        comparison.changed,
        library_change("it loads the library @rpath/Extra.dylib, which astral doesn't")
    );
    assert_eq!(comparison.added, ["Frameworks/Extra.dylib"]);
    assert!(!comparison.is_only_signed_again());
}

#[test]
fn removed_files_are_named_and_removed_extensions_are_fine() {
    let mut files = resigned(BY_CODESIGN);
    files.retain(|(name, _)| !name.starts_with("PlugIns/"));
    assert!(compared("comparison-extensions", &files).is_only_signed_again());

    files.retain(|(name, _)| *name != "Assets.car");
    let comparison = compared("comparison-missing", &files);
    assert!(comparison.missing.contains(&"Assets.car".to_owned()));
    assert!(!comparison.is_only_signed_again());
}

#[test]
fn a_browser_reads_the_file_once_and_forgets_what_it_read() {
    let directory = temporary("comparison-parts");
    let [released, signed] = ["released.ipa", "signed.ipa"].map(|file| directory.0.join(file));
    write(&released, &app(RELEASED));
    write(&signed, &resigned(BY_CODESIGN));
    let bytes = std::fs::read(signed).expect("signed app");
    let file = PartialFile::new(bytes.len() as u64);
    let mut comparing = Comparing::with(vec![ipa_recipe::describe(&released).expect("recipe")]);

    for _ in 0..=2 * bytes.len().div_ceil(BLOCK) {
        match compare_step(&file, &mut comparing) {
            Step::Wants(wanted) => {
                let start = wanted.offset as usize;
                let part = bytes[start..start + wanted.length as usize].to_vec();
                file.supply(wanted.offset, part);
            }
            Step::Compared(comparison) => {
                assert_eq!(comparison, Comparison::default());
                return;
            }
            other => panic!("{other:?}"),
        }
    }

    panic!("it kept asking for the same parts");
}

#[test]
fn a_recipe_needs_astrals_signature_for_this_very_version() {
    let directory = temporary("comparison-signed");
    let ipa = directory.0.join("astral-1.0.0.ipa");
    write(&ipa, &app(RELEASED));
    let bytes = std::fs::read(ipa_recipe::write(&ipa).expect("written")).expect("recipe");
    let key = SigningKey::from_bytes(&[7; 32]);
    let public = STANDARD.encode(key.verifying_key().to_bytes());
    let signature = STANDARD.encode(
        key.sign(&signed_message("astral-1.0.0.ipa", &bytes))
            .to_bytes(),
    );

    assert_eq!(
        signed_recipe(&public, "astral-1.0.0.ipa", &bytes, &signature),
        Recipe::decode(&bytes)
    );
    assert!(signed_recipe(&public, "astral-1.0.1.ipa", &bytes, &signature).is_none());
    assert!(signed_recipe(release_key(), "astral-1.0.0.ipa", &bytes, &signature).is_none());
}

#[test]
fn a_damaged_file_is_no_release() {
    let recipes = Vec::new();

    assert!(
        Comparing::with(recipes)
            .go_on(Cursor::new(b"not an app".to_vec()))
            .is_err()
    );
}
