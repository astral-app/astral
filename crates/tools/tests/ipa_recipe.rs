use crate::support;

use std::collections::BTreeMap;
use std::path::Path;

use astral_core::app::ipa_recipe::{Failure, Plan, Recipe};
use astral_core::settings::pages::rebuild::download;
use astral_tools::adhoc_sign::{SignOptions, sign};
use astral_tools::{ipa_recipe, macho};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::SigningKey;
use plist::{Dictionary, Value};
use support::{plist, read_zip, temporary, write_zip};

const APP: &str = "Payload/Discord.app/";
const PHOENIX: &str = "Frameworks/PhoenixFatClient.framework/PhoenixFatClient";
const PAGES: usize = 40;

fn noise(length: usize, seed: u32) -> Vec<u8> {
    let mut state = seed;

    (0..length)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect()
}

fn entitlements(group: &str) -> Dictionary {
    let mut values = Dictionary::new();
    values.insert("application-group".into(), Value::String(group.into()));
    values
}

fn signed(data: &[u8], group: &str) -> Vec<u8> {
    let entitlements = entitlements(group);

    let options = SignOptions {
        identifier: group,
        entitlements: Some(&entitlements),
        ..Default::default()
    };

    sign(data, &options).expect("signed")
}

fn segment(name: &[u8], offset: usize, size: usize, section: Option<usize>) -> Vec<u8> {
    let sections = usize::from(section.is_some());
    let mut command = vec![0u8; 72 + sections * 80];
    let length = command.len() as u32;
    command[0..4].copy_from_slice(&0x19u32.to_le_bytes());
    command[4..8].copy_from_slice(&length.to_le_bytes());
    command[8..8 + name.len()].copy_from_slice(name);
    command[32..40].copy_from_slice(&(size as u64).to_le_bytes());
    command[40..48].copy_from_slice(&(offset as u64).to_le_bytes());
    command[48..56].copy_from_slice(&(size as u64).to_le_bytes());
    command[64..68].copy_from_slice(&(sections as u32).to_le_bytes());

    if let Some(start) = section {
        command[72 + 48..72 + 52].copy_from_slice(&(start as u32).to_le_bytes());
    }

    command
}

fn library(seed: u32) -> Vec<u8> {
    let text = PAGES * 4096;
    let commands = [
        segment(b"__TEXT", 0, text, Some(4096)),
        segment(b"__LINKEDIT", text, 512, None),
    ]
    .concat();
    let mut data = support::machine_header(macho::TYPE_DYLIB, 32);
    data[16..20].copy_from_slice(&2u32.to_le_bytes());
    data[20..24].copy_from_slice(&(commands.len() as u32).to_le_bytes());
    data.extend(commands);
    data.resize(4096, 0);
    data.extend(noise(text + 512 - 4096, seed));

    data
}

fn info(identifier: &str, build: &str) -> Vec<u8> {
    plist(&[
        ("CFBundleIdentifier", Value::String(identifier.into())),
        ("CFBundleExecutable", Value::String("Discord".into())),
        ("AstralDiscordBuild", Value::String(build.into())),
    ])
}

fn release(phoenix: &[u8], astral: u32) -> Vec<(String, Vec<u8>)> {
    [
        ("Info.plist", info("com.hammerandchisel.discord", "128461")),
        (PHOENIX, signed(phoenix, "group.discord")),
        ("assets/icon.png", noise(300_000, 3)),
        (
            "Frameworks/astral.dylib",
            signed(&library(astral), "astral"),
        ),
        ("astral.bundle/i18n.bin", noise(9_000, astral)),
    ]
    .into_iter()
    .map(|(name, data)| (format!("{APP}{name}"), data))
    .collect()
}

fn publish(path: &Path, entries: &[(String, Vec<u8>)]) -> Recipe {
    let borrowed: Vec<(&str, Vec<u8>)> = entries
        .iter()
        .map(|(name, data)| (name.as_str(), data.clone()))
        .collect();
    write_zip(path, &borrowed);
    let written = ipa_recipe::write(path).expect("recipe");

    Recipe::decode(&std::fs::read(written).expect("recipe file")).expect("decoded")
}

fn install(bundle: &Path, entries: &[(String, Vec<u8>)]) {
    for (name, data) in entries {
        let path = bundle.join(name.strip_prefix(APP).expect("inside the app"));
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, data).expect("installed file");
    }
}

fn resigned(entries: &[(String, Vec<u8>)]) -> Vec<(String, Vec<u8>)> {
    entries
        .iter()
        .map(|(name, data)| {
            let data = if name.ends_with("Info.plist") {
                info("com.hammerandchisel.discord.TEAM123456", "128461")
            } else if macho::parse(data).is_ok() {
                let injected = macho::add_weak_dylib(data, "@rpath/Signer.dylib").expect("load");
                signed(&injected, "group.discord.TEAM123456 with a longer name")
            } else {
                data.clone()
            };

            (name.clone(), data)
        })
        .collect()
}

fn rebuild(recipe: &Recipe, plan: &Plan, ipa: &Path, bundle: &Path) -> BTreeMap<String, Vec<u8>> {
    let published = std::fs::read(ipa).expect("ipa");
    let parts = download(
        plan,
        |range| Some(published[range.start as usize..range.end as usize].to_vec()),
        |_| true,
    )
    .expect("downloaded");
    let output = bundle.with_file_name("rebuilt.ipa");
    recipe
        .assemble(bundle, plan, &parts, &output, || false)
        .expect("assembled");

    read_zip(&output)
}

#[test]
fn a_resigned_app_becomes_the_new_release_from_astral_files_alone() {
    let directory = temporary("ipa-recipe");
    let ipa = directory.0.join("new.ipa");
    let bundle = directory.0.join("Installed.app");
    let phoenix = library(1);
    install(&bundle, &resigned(&release(&phoenix, 10)));
    let recipe = publish(&ipa, &release(&phoenix, 11));

    let plan = recipe.plan(&bundle).expect("plan");
    let names: Vec<&str> = plan
        .fetched
        .iter()
        .map(|index| recipe.entries[*index].name.trim_start_matches(APP))
        .collect();

    assert_eq!(recipe.discord_build, "128461");
    assert_eq!(
        names,
        [
            "Info.plist",
            "Frameworks/astral.dylib",
            "astral.bundle/i18n.bin"
        ]
    );
    assert!(!plan.lacks_discord_files);
    assert!(plan.download() < recipe.ipa_size / 2);
    assert_eq!(rebuild(&recipe, &plan, &ipa, &bundle), read_zip(&ipa));
}

#[test]
fn files_the_installed_app_lacks_are_downloaded_too() {
    let directory = temporary("ipa-recipe-missing");
    let ipa = directory.0.join("new.ipa");
    let bundle = directory.0.join("Installed.app");
    let phoenix = library(1);
    let mut kept = resigned(&release(&phoenix, 11));
    kept.retain(|(name, _)| !name.ends_with("icon.png"));
    let mut published = release(&phoenix, 11);
    published.push((format!("{APP}assets/large.bin"), noise(900_000, 5)));
    kept.push((format!("{APP}assets/large.bin"), noise(900_000, 5)));
    install(&bundle, &kept);
    let recipe = publish(&ipa, &published);

    let plan = recipe.plan(&bundle).expect("plan");

    assert!(plan.lacks_discord_files);
    assert_eq!(rebuild(&recipe, &plan, &ipa, &bundle), read_zip(&ipa));
}

#[test]
fn a_changed_discord_binary_is_never_downloaded_again() {
    let directory = temporary("ipa-recipe-changed");
    let bundle = directory.0.join("Installed.app");
    let published: Vec<(String, Vec<u8>)> = ["", "assets/a", "assets/b"]
        .into_iter()
        .zip([
            info("com.hammerandchisel.discord", "128461"),
            noise(3 << 20, 1),
            noise(9 << 20, 2),
        ])
        .map(|(name, data)| {
            let name = if name.is_empty() { "Info.plist" } else { name };
            (format!("{APP}{name}"), data)
        })
        .collect();
    let recipe = publish(&directory.0.join("new.ipa"), &published);
    install(&bundle, &published);
    std::fs::write(bundle.join("assets/a"), noise(3 << 20, 9)).expect("changed file");

    assert_eq!(recipe.plan(&bundle), Err(Failure::Changed));
}

#[test]
fn a_stopped_or_failed_download_reports_why() {
    let plan = Plan {
        spans: vec![0..5 << 20, 6 << 20..7 << 20],
        ..Plan::default()
    };

    let mut asked = Vec::new();

    let stopped = download(
        &plan,
        |range| {
            asked.push(range.clone());
            Some(vec![0; (range.end - range.start) as usize])
        },
        |done| done < 4 << 20,
    );

    assert_eq!(stopped.err(), Some(Failure::Stopped));
    assert_eq!(asked, [0..2 << 20, 2 << 20..4 << 20]);
    assert_eq!(
        download(&plan, |_| None, |_| true).err(),
        Some(Failure::Download)
    );
}

#[test]
fn a_recipe_is_read_only_when_it_was_signed_for_this_very_release() {
    let directory = temporary("ipa-recipe-signed");
    let ipa = directory.0.join("astral-0.2.0.ipa");
    let recipe = publish(&ipa, &release(&library(1), 11));
    let written = directory.0.join("astral-0.2.0.ipa-recipe");
    let key = SigningKey::from_bytes(&[7; 32]);
    let public = STANDARD.encode(key.verifying_key().to_bytes());
    let other = STANDARD.encode(SigningKey::from_bytes(&[8; 32]).verifying_key().to_bytes());
    let bytes = std::fs::read(&written).expect("recipe");
    let signature = std::fs::read(ipa_recipe::sign(&written, &key).expect("signed")).expect("sig");

    let read = |key: &str, name: &str, bytes: &[u8], signature: &[u8]| {
        Recipe::decode_signed(key, name, bytes, signature)
    };

    let changed = [bytes.as_slice(), &[0]].concat();

    assert_eq!(
        read(&public, "astral-0.2.0.ipa", &bytes, &signature),
        Some(recipe)
    );
    assert_eq!(read(&public, "astral-0.3.0.ipa", &bytes, &signature), None);
    assert_eq!(
        read(&public, "astral-0.2.0.ipa", &changed, &signature),
        None
    );
    assert_eq!(read(&other, "astral-0.2.0.ipa", &bytes, &signature), None);
    assert_eq!(read(&public, "astral-0.2.0.ipa", &bytes, b""), None);
}
