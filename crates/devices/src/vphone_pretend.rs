//! A second Discord app on the vphone that only ever talks to `astral studio serve`. It has its own data and keychain,
//! so the real app's login is never in reach.

use std::path::{Path, PathBuf};

use astral_tools_build::flags::Flags;
use astral_tools_build::repo;
use plist::{Dictionary, Value};
use serde_json::json;

use crate::vphone_client::{Client, DISCORD_BUNDLE_ID};
use crate::vphone_deploy::{discord_bundle, jailbreak_root};
use crate::vphone_ssh;

const VPHONE: &str = "vphone";
pub const BUNDLE_ID: &str = "com.hammerandchisel.discord.pretend";
const NAME: &str = "Pretend Discord";
const TEAM: &str = "ASTRAL";
const ADDRESS_KEY: &str = "AstralPretendDiscord";
/// The computer's own loopback, as the vphone's network reaches it.
const ADDRESS: &str = "192.168.127.1:9327";
const DYLIB: &str = "astral-pretend.dylib";
const FILTER: &str = "astral-pretend.plist";
const STAGED: &str = "/var/mobile/Documents/astral-pretend";
const REAL_ROOT: &str = "/rootfs/private";
const COPY: &str = "/var/mobile/Documents/pretend.tgz";
const EXTENSIONS: &str = "AstralExtensions.toml";
/// Links must keep opening the real app.
const DROPPED_KEYS: [&str; 1] = ["CFBundleURLTypes"];

fn filter() -> String {
    format!("{{ Filter = {{ Bundles = ( \"{BUNDLE_ID}\" ); }}; }}\n")
}

pub fn pretend_info(mut info: Dictionary) -> Dictionary {
    for key in DROPPED_KEYS {
        info.remove(key);
    }

    let mut transport = Dictionary::new();
    transport.insert("NSAllowsArbitraryLoads".into(), Value::Boolean(true));
    info.insert("CFBundleIdentifier".into(), BUNDLE_ID.into());
    info.insert("CFBundleDisplayName".into(), NAME.into());
    info.insert(ADDRESS_KEY.into(), ADDRESS.into());
    info.insert("NSAppTransportSecurity".into(), transport.into());
    info
}

pub fn pretend_entitlements() -> Dictionary {
    let identifier = format!("{TEAM}.{BUNDLE_ID}");
    let mut entitlements = Dictionary::new();
    entitlements.insert("application-identifier".into(), identifier.clone().into());
    entitlements.insert("com.apple.developer.team-identifier".into(), TEAM.into());
    entitlements.insert(
        "keychain-access-groups".into(),
        Value::Array(vec![identifier.into()]),
    );
    entitlements.insert("get-task-allow".into(), true.into());
    entitlements
}

fn run(folder: &Path, program: &str, arguments: &[&str]) -> Result<(), String> {
    repo::run(folder, program, &repo::strings(arguments))
}

/// Copies the installed Discord off the phone, without its extensions.
fn fetch_discord(client: &Client, work: &Path) -> Result<PathBuf, String> {
    let bundle = discord_bundle(client)?;
    let (folder, app) = bundle
        .rsplit_once('/')
        .ok_or("Discord has no bundle path")?;
    let archive = format!("{REAL_ROOT}{COPY}");
    let command = format!(
        "cd {} && tar --exclude '{app}/PlugIns' -czf {archive} {app}",
        vphone_ssh::shell_quote(&format!("{REAL_ROOT}{folder}"))
    );
    vphone_ssh::run(VPHONE, &command, true)?;
    let local = work.join("discord.tgz");
    let pulled = client.pull(COPY, &local);
    client.try_call("files.remove", json!({ "path": COPY }));
    pulled?;
    let payload = work.join("Payload");
    std::fs::create_dir_all(&payload).map_err(|error| error.to_string())?;
    run(&payload, "tar", &["xzf", "../discord.tgz"])?;

    Ok(payload.join(app))
}

fn install_app(client: &Client) -> Result<(), String> {
    let work = repo::scratch()?;
    let app = fetch_discord(client, &work.0)?;
    let info = app.join("Info.plist");
    let read: Dictionary = plist::from_file(&info).map_err(|error| error.to_string())?;
    plist::to_file_binary(&info, &pretend_info(read)).map_err(|error| error.to_string())?;
    let _ = std::fs::remove_file(app.join(EXTENSIONS));
    let entitlements = work.0.join("entitlements.plist");
    plist::to_file_xml(&entitlements, &pretend_entitlements())
        .map_err(|error| error.to_string())?;
    let app = app.to_string_lossy();
    run(
        &work.0,
        "codesign",
        &[
            "--force",
            "--sign",
            "-",
            "--entitlements",
            "entitlements.plist",
            &app,
        ],
    )?;
    run(
        &work.0,
        "zip",
        &["-q", "-r", "-y", "-1", "pretend.ipa", "Payload"],
    )?;
    client.install(&work.0.join("pretend.ipa"))
}

fn version(client: &Client, bundle: &str) -> Option<String> {
    let info = client.app_info(bundle).ok()?;
    Some(info.get("build")?.as_str()?.to_owned())
}

/// Makes the app when it is missing or older than Discord, puts a build of astral made for it next to the one Discord uses, and opens it.
pub fn pretend(client: &Client, arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("vphone pretend")
        .boolean("fresh")
        .parse(arguments)?;
    let made = version(client, BUNDLE_ID);

    if flags.flag("fresh") || made.is_none() || made != version(client, DISCORD_BUNDLE_ID) {
        println!("making the {NAME} app from the installed Discord");
        install_app(client)?;
    }

    let root = jailbreak_root(client)?;
    let dylib = crate::ios_package::swap_dylib(&["pretend"])?;
    let folder = format!("{root}/{}", crate::ios_package::TWEAK_DIRECTORY);
    let work = repo::scratch()?;
    let written = work.0.join(FILTER);
    std::fs::write(&written, filter()).map_err(|error| error.to_string())?;
    client.try_call("apps.terminate", json!({ "bundle_id": BUNDLE_ID }));

    for (file, name) in [(&dylib, DYLIB), (&written, FILTER)] {
        vphone_ssh::install_as_root(VPHONE, file, STAGED, &format!("{folder}/{name}"))?;
    }

    client.try_call("screen.unlock", json!({ "timeout_ms": 5000 }));
    client.call("apps.launch", json!({ "bundle_id": BUNDLE_ID }))?;
    println!("opened {NAME}; log in with any email and password while astral studio serve runs");
    Ok(())
}
