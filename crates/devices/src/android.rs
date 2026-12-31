use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::adb;
use astral_tools_build::android_part::{Foundation, Part};
use astral_tools_build::apk_patcher::Placement;
use astral_tools_build::files;
use astral_tools_build::flags::{Flags, environment};
use astral_tools_build::repo::{self, strings};
use astral_tools_build::sbom;

const API_LEVEL: &str = "28";

const SWAP_PROFILE: &str = "swap";
const PACKAGE: &str = "astral-android";
pub const NATIVE_LIBRARY: &str = "libastral.so";
const AUDIT_SECTION: &str = ".dep-v0";

const ABIS: [(&str, &str); 2] = [
    ("arm64-v8a", "aarch64-linux-android"),
    ("x86_64", "x86_64-linux-android"),
];

const USAGE: &str = "usage: astral android <command>
  build [--abi <abi>] [--native <directory>] [--output <directory>] [--slim] [--separate-part] [<Discord APK>...]
  deploy --device <adb serial> --mode <module|sideload> <APK>...
  download [--channel alpha|pinned] [--output <directory>]
  pin <android-compat.toml>
  spare-key <empty directory>
  symbolicate [--library <unstripped libastral.so>] <report>
  verify <APK>...
  version [--channel alpha|pinned]";

const TRACKER: &str = "https://tracker.vendetta.rocks/tracker";

const DISCORD_CERTIFICATE: &str =
    "3c39d23cf9367849a5c699395647fe0e5bfea5a1f1f40d8c717ddc70f8bfa113";

const RELEASE_CERTIFICATE: &str =
    "b79e5eedfdeef82099741e574f960b1d0c47379dc9200da4f91ec710159b4019";

const MAXIMUM_APK: u64 = 512 << 20;
pub const SCAN_SPLITS: [&str; 2] = ["base", "config.arm64_v8a"];
pub const INSTALL_SPLITS: [&str; 4] = ["base", "config.arm64_v8a", "config.xxhdpi", "config.en"];

pub fn ndk_toolchain(explicit: &str) -> Result<PathBuf, String> {
    let host = if cfg!(target_os = "macos") {
        "darwin-x86_64"
    } else {
        "linux-x86_64"
    };

    let mut candidates = vec![
        explicit.to_owned(),
        environment("ANDROID_NDK_HOME"),
        environment("ANDROID_NDK_LATEST_HOME"),
    ];
    let mut installed =
        files::glob(&PathBuf::from(environment("HOME")).join("Library/Android/sdk/ndk/*"));
    installed.reverse();
    candidates.extend(installed.iter().map(|path| repo::text(path)));
    candidates
        .into_iter()
        .filter(|candidate| !candidate.is_empty())
        .map(|root| {
            PathBuf::from(root)
                .join("toolchains/llvm/prebuilt")
                .join(host)
                .join("bin")
        })
        .find(|toolchain| toolchain.join("llvm-ar").exists())
        .ok_or_else(|| "no Android NDK; pass --ndk or set ANDROID_NDK_HOME".into())
}

pub fn commit() -> String {
    repo::output(
        &repo::path(&[]),
        "git",
        &strings(&["rev-parse", "--short=9", "HEAD"]),
    )
    .map(|commit| commit.trim().to_owned())
    .ok()
    .filter(|commit| !commit.is_empty())
    .unwrap_or_else(|| "unknown".to_owned())
}

fn target_variable(name: &str, triple: &str) -> String {
    format!("{name}_{}", triple.replace('-', "_"))
}

fn linker_variable(triple: &str) -> String {
    format!(
        "CARGO_TARGET_{}_LINKER",
        triple.to_ascii_uppercase().replace('-', "_")
    )
}

fn compiler_environment(toolchain: &Path, triple: &str) -> Vec<(String, String)> {
    let compiler = repo::text(&toolchain.join(format!("{triple}{API_LEVEL}-clang")));
    let cxx = repo::text(&toolchain.join(format!("{triple}{API_LEVEL}-clang++")));
    let archiver = repo::text(&toolchain.join("llvm-ar"));
    let versioned_target = format!("--target={triple}{API_LEVEL}");
    vec![
        (target_variable("CFLAGS", triple), versioned_target.clone()),
        (target_variable("CXXFLAGS", triple), versioned_target),
        (target_variable("CC", triple), compiler.clone()),
        (target_variable("CXX", triple), cxx),
        (target_variable("AR", triple), archiver),
        (linker_variable(triple), compiler),
    ]
}

fn strip(toolchain: &Path, built: &Path, library: &Path) -> Result<(), String> {
    repo::run(
        &repo::path(&[]),
        &repo::text(&toolchain.join("llvm-strip")),
        &[
            "--strip-all".to_owned(),
            format!("--keep-section={AUDIT_SECTION}"),
            "-o".to_owned(),
            repo::text(library),
            repo::text(built),
        ],
    )
}

pub fn build_natives(
    toolchain: &Path,
    targets: &[(&str, &str)],
    output: &Path,
    profile: &str,
) -> Result<Vec<(String, PathBuf)>, String> {
    let version = repo::read(&repo::path(&["version.txt"]))?.trim().to_owned();
    let mut environment: Vec<(String, String)> = targets
        .iter()
        .flat_map(|(_, triple)| compiler_environment(toolchain, triple))
        .collect();
    environment.push(("ASTRAL_VERSION".into(), version));
    environment.push(("ASTRAL_COMMIT".into(), commit()));
    let (name, value) = repo::PHONE_FEATURES;
    environment.push((name.into(), value.into()));
    let mut arguments = strings(&["build", "--profile", profile, "--quiet", "-p", PACKAGE]);

    for (_, triple) in targets {
        arguments.extend(strings(&["--target", triple]));
    }

    if let Some((std, panic)) = repo::release_std(profile) {
        arguments.push(std.to_owned());
        repo::add_rustflags(&mut environment, panic);
    }

    let triples: Vec<&str> = targets.iter().map(|(_, triple)| *triple).collect();

    if let Some(tpde) = repo::tpde_flags(profile, &triples, repo::tpde_plugin().as_deref()) {
        repo::add_rustflags(&mut environment, tpde);
    }

    if let Some(triple) = triples.first().filter(|_| repo::auditable()) {
        environment.push(sbom::embedded(PACKAGE, triple)?);
    }

    let borrowed: Vec<(&str, &str)> = environment
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    repo::run_with_env(&repo::path(&[]), &borrowed, "cargo", &arguments)?;
    targets
        .iter()
        .map(|(abi, triple)| {
            let built = repo::path(&["target", triple, profile, NATIVE_LIBRARY]);
            let directory = output.join(abi);
            std::fs::create_dir_all(&directory).map_err(|error| format!("{abi}: {error}"))?;
            let library = directory.join(NATIVE_LIBRARY);
            strip(toolchain, &built, &library)?;
            Ok(((*abi).to_owned(), library))
        })
        .collect()
}

fn wanted_abis(only: &str) -> Vec<(&'static str, &'static str)> {
    ABIS.iter()
        .filter(|(abi, _)| only.is_empty() || only.split(',').any(|wanted| wanted == *abi))
        .copied()
        .collect()
}

pub fn core(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("android-core")
        .string("ndk", "")
        .string("abi", "")
        .string(
            "output",
            &repo::text(&repo::path(&["apps", "android", "build", "native"])),
        )
        .parse(arguments)?;
    let toolchain = ndk_toolchain(&flags.get("ndk"))?;
    let targets = wanted_abis(&flags.get("abi"));

    for (_, library) in build_natives(
        &toolchain,
        &targets,
        Path::new(&flags.get("output")),
        &repo::rust_profile(),
    )? {
        println!("{}", library.display());
    }

    Ok(())
}

pub fn apk_inputs(paths: &[String]) -> Result<Vec<PathBuf>, String> {
    let mut inputs: Vec<PathBuf> = Vec::new();

    for input in paths {
        let absolute = std::fs::canonicalize(input).map_err(|error| format!("{input}: {error}"))?;
        let apk = absolute
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("apk"));

        if !absolute.is_file() || !apk || inputs.contains(&absolute) {
            return Err(format!("expected distinct APK files: {input}"));
        }

        inputs.push(absolute);
    }

    Ok(inputs)
}

fn native_libraries(prebuilt: &str, only: &str) -> Result<Vec<(String, PathBuf)>, String> {
    let wanted = wanted_abis(only);

    if !prebuilt.is_empty() {
        return wanted
            .iter()
            .map(|(abi, _)| {
                let library = PathBuf::from(prebuilt).join(abi).join(NATIVE_LIBRARY);

                if library.is_file() {
                    Ok(((*abi).to_owned(), library))
                } else {
                    Err(format!("{} is missing", library.display()))
                }
            })
            .collect();
    }

    let toolchain = ndk_toolchain("")?;
    let directory = repo::path(&["apps", "android", "build", "native"]);
    build_natives(&toolchain, &wanted, &directory, &repo::rust_profile())
}

pub fn swap_library(abi: &str) -> Result<PathBuf, String> {
    let toolchain = ndk_toolchain("")?;
    let directory = repo::path(&["apps", "android", "build", SWAP_PROFILE]);
    build_natives(&toolchain, &wanted_abis(abi), &directory, SWAP_PROFILE)?
        .into_iter()
        .next()
        .map(|(_, library)| library)
        .ok_or_else(|| format!("astral builds no {NATIVE_LIBRARY} for {abi}"))
}

fn build(arguments: &[String]) -> Result<(), String> {
    let default = repo::text(&repo::path(&["apps", "android", "build", "astral"]));
    let flags = Flags::new("android build")
        .string("abi", "")
        .string("native", "")
        .string("output", &default)
        .boolean("slim")
        .boolean("separate-part")
        .parse(arguments)?;
    let inputs = apk_inputs(&flags.rest)?;
    let slim = flags.flag("slim");
    let natives = native_libraries(&flags.get("native"), &flags.get("abi"))?;
    std::fs::create_dir_all(flags.get("output")).map_err(|error| error.to_string())?;
    let output = std::fs::canonicalize(flags.get("output")).map_err(|error| error.to_string())?;
    let release_module = crate::android_module::build(&natives, &output)?;

    if inputs.is_empty() {
        println!("{}", release_module.display());
        return Ok(());
    }

    let loader = sideload_loader(&natives, &output)?;

    let placement = if flags.flag("separate-part") {
        Placement::SeparatePart
    } else {
        Placement::InsideDiscord
    };

    let mut opened = false;
    let mut foundation = Foundation::default();
    let mut version_code = None;

    for input in &inputs {
        let name = input
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let target = output.join("sideload").join(&name);
        files::copy(input, &target)?;

        if !is_config_split(&name) {
            astral_tools_build::apk_patcher::embed_loader(&target, &loader, placement)?;
            add_launcher_icons(&target)?;
            version_code = discord_version_code(&target)?;
        }

        opened |= open_phoenix_access(&target)?;
        foundation.add(&name, &target)?;

        if !is_config_split(&name) {
            open_addon_pages(&target)?;
        }

        register_link_scheme(&target)?;

        if slim {
            let slimmed = astral_tools_build::apk_slim::slim(&target)?;
            println!(
                "removed {} React Native files Phoenix never loads from {name} ({:.1} MB)",
                slimmed.dropped,
                slimmed.bytes as f64 / 1_000_000.0
            );
        }

        astral_tools_build::apk_patcher::seal(&target, &loader)?;
        println!("{}", target.display());
    }

    let _ = std::fs::remove_dir_all(output.join("sideload-resources"));

    if placement == Placement::SeparatePart {
        Part {
            version: repo::read(&repo::path(&["version.txt"]))?.trim(),
            discord_version_code: version_code.ok_or("Discord's main APK is missing")?,
            foundation: &foundation.identifier(),
        }
        .write(&loader, &output.join("sideload"), &output)?;
    }

    if !opened {
        return Err("no split carried the Phoenix host; the access gate was not opened".into());
    }

    Ok(())
}

fn discord_version_code(apk: &Path) -> Result<Option<u32>, String> {
    let manifest = astral_tools_build::ipa_archive::Ipa::open(apk)?.read(MANIFEST)?;

    astral_tools_build::axml::integer_attribute(&manifest, "manifest", "versionCode")
}

fn sideload_loader(
    natives: &[(String, PathBuf)],
    output: &Path,
) -> Result<astral_tools_build::apk_patcher::Loader, String> {
    let library = natives
        .iter()
        .find(|(abi, _)| abi == astral_tools_build::apk_patcher::SIDELOAD_ABI)
        .map(|(_, library)| library)
        .ok_or_else(|| {
            format!(
                "the patched APKs need the {} library",
                astral_tools_build::apk_patcher::SIDELOAD_ABI
            )
        })?;
    let resources = output.join("sideload-resources");
    crate::stage::stage_resources(&resources)?;
    astral_tools_build::apk_patcher::loader(
        library,
        &resources,
        astral_tools_build::apk_patcher::signing_key()?,
    )
}

fn deploy(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("android deploy")
        .string("device", "")
        .string("mode", "")
        .parse(arguments)?;
    let (serial, mode) = (flags.get("device"), flags.get("mode"));

    if serial.is_empty() || (mode != "module" && mode != "sideload") || flags.rest.is_empty() {
        return Err(USAGE.into());
    }

    let inputs = apk_inputs(&flags.rest)?;

    if mode == "module" && inputs.len() != 1 {
        return Err("module deployment takes exactly one astral module APK".into());
    }

    let device = adb::open(&serial)?;
    device.install_multiple(&inputs, "-r")?;

    if mode == "module" {
        for command in [
            "sh /data/adb/modules/zygisk_vector/cli modules enable app.astral.android",
            "sh /data/adb/modules/zygisk_vector/cli scope set app.astral.android com.discord/0",
        ] {
            device.root_shell(command)?;
        }
    }

    device.shell("am force-stop com.discord")?;
    device
        .shell("monkey -p com.discord -c android.intent.category.LAUNCHER 1")
        .map(|_| ())
}

fn tracker_get(url: &str) -> Result<crate::http::Response, String> {
    let agent = crate::http::agent(Duration::from_secs(600));
    let mut last = String::new();

    for attempt in 1..=4u64 {
        match agent.get(url).call() {
            Ok(response) if crate::http::status(&response) < 400 => return Ok(response),
            Ok(response) if crate::http::status(&response) < 500 => {
                let code = crate::http::status(&response);
                return Err(format!(
                    "HTTP {code}: {}",
                    crate::http::text(response).unwrap_or_default()
                ));
            }
            Ok(response) => last = format!("HTTP {}", crate::http::status(&response)),
            Err(error) => last = error.to_string(),
        }

        if attempt < 4 {
            std::thread::sleep(Duration::from_secs(attempt * attempt * 5));
        }
    }

    Err(last)
}

const PINNED: &str = "pinned";

#[derive(serde::Deserialize)]
struct Pin {
    channel: String,
    version: i64,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Scan {
    #[serde(default)]
    channel: String,
    #[serde(default)]
    version_code: i64,
    supported: bool,
}

fn pin_path() -> PathBuf {
    repo::path(&["packages", "release", "discord-android.toml"])
}

fn parse_pin(source: &str) -> Result<Pin, String> {
    toml::from_str(source).map_err(|error| format!("discord-android.toml: {error}"))
}

pub fn pin_after_scan(pin: &str, scan: &str) -> Result<Option<String>, String> {
    let pinned = parse_pin(pin)?;
    let scan: Scan =
        toml::from_str(scan).map_err(|error| format!("read the Android scan: {error}"))?;
    let newer = scan.channel == pinned.channel && scan.version_code > pinned.version;

    Ok((scan.supported && newer).then(|| {
        format!(
            "channel = \"{}\"\nversion = {}\n",
            scan.channel, scan.version_code
        )
    }))
}

fn pin(arguments: &[String]) -> Result<(), String> {
    let [scan] = arguments else {
        return Err(USAGE.into());
    };

    let path = pin_path();
    let current = repo::read(&path)?;

    match pin_after_scan(&current, &repo::read(Path::new(scan))?)? {
        Some(updated) => {
            std::fs::write(&path, &updated)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            println!("Releases move to Discord {}", parse_pin(&updated)?.version);
        }
        None => println!("Releases stay on Discord {}", parse_pin(&current)?.version),
    }

    Ok(())
}

pub fn version_code(channel: &str) -> Result<i64, String> {
    if channel == PINNED {
        return Ok(parse_pin(&repo::read(&pin_path())?)?.version);
    }

    let index: Value = tracker_get(&format!("{TRACKER}/index"))
        .map_err(|error| format!("read the Discord APK index: {error}"))
        .and_then(crate::http::text)
        .and_then(|text| serde_json::from_str(&text).map_err(|error| error.to_string()))
        .map_err(|error| format!("parse the Discord APK index: {error}"))?;
    let latest = index
        .get("latest")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    latest
        .get(channel)
        .and_then(Value::as_i64)
        .filter(|code| *code > 0)
        .ok_or_else(|| {
            let channels: Vec<&String> = latest.keys().collect();
            format!(
                "no Discord {channel:?} channel; the tracker lists {}",
                channels
                    .iter()
                    .map(|name| name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
}

pub fn split_url(code: i64, split: &str) -> String {
    format!("{TRACKER}/download/{code}/{split}")
}

fn download_split(code: i64, split: &str, directory: &Path) -> Result<PathBuf, String> {
    let response = tracker_get(&split_url(code, split))
        .map_err(|error| format!("download Discord {code} {split}: {error}"))?;
    let mut bytes = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(MAXIMUM_APK + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;

    if bytes.len() as u64 > MAXIMUM_APK {
        return Err(format!(
            "Discord {code} {split} is larger than {} MiB",
            MAXIMUM_APK >> 20
        ));
    }

    let destination = directory.join(format!("{split}.apk"));
    std::fs::write(&destination, bytes).map_err(|error| error.to_string())?;
    Ok(destination)
}

fn verify_signer(apk: &Path, certificate: &str, owner: &str) -> Result<(), String> {
    let name = apk
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let bytes = std::fs::read(apk).map_err(|error| format!("{name}: {error}"))?;
    let digests = astral_tools_build::apk_signing::verify(&bytes)
        .map_err(|error| format!("{name} does not verify: {error}"))?;

    if digests.iter().any(|digest| digest == certificate) {
        Ok(())
    } else {
        Err(format!(
            "{name} is not signed by {owner}: {}",
            digests.join(", ")
        ))
    }
}

fn verify_apk(apk: &Path) -> Result<(), String> {
    verify_signer(apk, DISCORD_CERTIFICATE, "Discord")
}

pub fn verify_release(arguments: &[String]) -> Result<(), String> {
    let apks = apk_inputs(arguments)?;

    if apks.is_empty() {
        return Err(USAGE.into());
    }

    for apk in apks {
        verify_signer(&apk, RELEASE_CERTIFICATE, "astral's release key")?;
        println!("{} carries astral's release key", apk.display());
    }

    Ok(())
}

fn spare_key(arguments: &[String]) -> Result<(), String> {
    let [directory] = arguments else {
        return Err(USAGE.into());
    };

    println!("Keep these files offline, and never in the repository:");

    for path in astral_tools_build::apk_patcher::prepare_spare_key(Path::new(directory))? {
        println!("  {}", path.display());
    }

    Ok(())
}

pub fn apk_cache(code: i64) -> PathBuf {
    let explicit = environment("ASTRAL_APK_CACHE");

    let root = if explicit.is_empty() {
        crate::android_module::tools_cache().with_file_name("discord-apks")
    } else {
        PathBuf::from(explicit)
    };

    root.join(code.to_string())
}

fn cached_split(code: i64, split: &str, directory: &Path) -> Result<PathBuf, String> {
    let cached = apk_cache(code).join(format!("{split}.apk"));
    let destination = directory.join(format!("{split}.apk"));

    if cached.is_file() && verify_apk(&cached).is_ok() {
        files::copy(&cached, &destination)?;
        return Ok(destination);
    }

    let downloaded = download_split(code, split, directory)?;
    verify_apk(&downloaded)?;

    if let Some(parent) = cached.parent()
        && std::fs::create_dir_all(parent).is_ok()
        && let Err(error) = files::copy(&downloaded, &cached)
    {
        eprintln!("Failed to cache Discord {code} {split}: {error}");
    }

    Ok(downloaded)
}

pub fn download_apks(
    channel: &str,
    splits: &[&str],
    directory: &Path,
) -> Result<(i64, Vec<PathBuf>), String> {
    let code = version_code(channel)?;
    let apks = splits
        .iter()
        .map(|split| cached_split(code, split, directory))
        .collect::<Result<Vec<_>, String>>()?;
    Ok((code, apks))
}

fn download(arguments: &[String]) -> Result<(), String> {
    let default = repo::text(&repo::path(&["apps", "android", "build", "discord"]));
    let flags = Flags::new("android download")
        .string("channel", "alpha")
        .string("output", &default)
        .parse(arguments)?;
    let output = PathBuf::from(flags.get("output"));
    std::fs::create_dir_all(&output).map_err(|error| error.to_string())?;
    let (code, apks) = download_apks(&flags.get("channel"), &INSTALL_SPLITS, &output)?;
    println!(
        "Discord {} {code}, signed by Discord:",
        flags.get("channel")
    );

    for apk in apks {
        println!("{}", apk.display());
    }

    Ok(())
}

fn version(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("android version")
        .string("channel", "alpha")
        .parse(arguments)?;
    println!("{}", version_code(&flags.get("channel"))?);
    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments.first().map(String::as_str) {
        Some("symbolicate") => crate::android_symbols::run(&arguments[1..]),
        Some("spare-key") => spare_key(&arguments[1..]),
        Some("pin") => pin(&arguments[1..]),
        Some("verify") => verify_release(&arguments[1..]),
        Some("version") => version(&arguments[1..]),
        Some("build") => build(&arguments[1..]),
        Some("deploy") => deploy(&arguments[1..]),
        Some("download") => download(&arguments[1..]),
        _ => Err(USAGE.into()),
    }
}

fn open_phoenix_access(apk: &std::path::Path) -> Result<bool, String> {
    let mut archive = astral_tools_build::ipa_archive::Ipa::open(apk)?;

    let Some(entry) = astral_tools_build::phoenix::android_access_gate_entry(&mut archive)? else {
        return Ok(false);
    };

    astral_tools_build::ipa_archive::rewrite(
        apk,
        "phoenix-access",
        |name| {
            if name == entry {
                astral_tools_build::ipa_archive::Action::Patch(Box::new(
                    astral_tools_build::phoenix::patch_android_access_gate,
                ))
            } else {
                astral_tools_build::ipa_archive::Action::Keep
            }
        },
        Vec::new(),
    )?;
    println!("opened Phoenix's access gate in {}", apk.display());
    Ok(true)
}

fn add_launcher_icons(apk: &std::path::Path) -> Result<(), String> {
    let pictures = repo::path(&["apps", "android", "app-icons"]);

    if astral_tools_build::launcher_icons::add(apk, &pictures)? {
        println!("added astral's home screen icons to {}", apk.display());
    } else {
        println!(
            "Discord has no launcher entry with an icon to copy; astral's icons were left out"
        );
    }

    Ok(())
}

const MANIFEST: &str = "AndroidManifest.xml";
const LINK_ACTIVITY: &str = "com.discord.main.MainActivity";
const LINK_SCHEME: &str = "astral";

fn register_link_scheme(apk: &std::path::Path) -> Result<(), String> {
    let name = apk
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();

    if is_config_split(name) {
        return Ok(());
    }

    let manifest = astral_tools_build::ipa_archive::Ipa::open(apk)?.read(MANIFEST)?;

    let Some(patched) =
        astral_tools_build::axml::add_scheme_filter(&manifest, LINK_ACTIVITY, LINK_SCHEME)?
    else {
        return Ok(());
    };

    astral_tools_build::ipa_archive::rewrite(
        apk,
        "link-scheme",
        |entry| {
            if entry == MANIFEST {
                let patched = patched.clone();
                astral_tools_build::ipa_archive::Action::Patch(Box::new(move |_| Ok(patched)))
            } else {
                astral_tools_build::ipa_archive::Action::Keep
            }
        },
        Vec::new(),
    )?;
    println!("registered {LINK_SCHEME}:// links in {}", apk.display());
    Ok(())
}

fn open_addon_pages(apk: &Path) -> Result<(), String> {
    let catalog = repo::read(&repo::path(&["packages", "catalog", "index.toml"]))?;
    let patterns = astral_tools_build::web_links::addon_patterns(&catalog)?;

    if astral_tools_build::web_links::add(apk, &patterns)? {
        println!("astral.llc addon pages open in {}", apk.display());
    } else {
        println!("Discord verifies no web links, so astral.llc addon pages stay in the browser");
    }

    Ok(())
}

const CONFIG_SPLIT_PREFIX: &str = "config.";

pub fn is_config_split(file_name: &str) -> bool {
    file_name.starts_with(CONFIG_SPLIT_PREFIX)
}
