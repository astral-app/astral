use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::adb;
use crate::files;
use crate::flags::{Flags, environment};
use crate::repo::{self, strings};

const API_LEVEL: &str = "28";
const NATIVE_LIBRARY: &str = "libastral.so";
const ABIS: [(&str, &str); 2] = [
    ("arm64-v8a", "aarch64-linux-android"),
    ("x86_64", "x86_64-linux-android"),
];
const USAGE: &str = "usage: astral android <command>
  build [--abi <abi>] [--native <directory>] [--output <directory>] [--patcher <LSPatch.jar> <Discord APK>...]
  deploy --device <adb serial> --mode <module|sideload> <APK>...
  download [--channel alpha] [--output <directory>]
  stub [--java-home <JDK>]
  tools [--output <directory>]
  version [--channel alpha]";
const TRACKER: &str = "https://tracker.vendetta.rocks/tracker";
const DISCORD_CERTIFICATE: &str =
    "3c39d23cf9367849a5c699395647fe0e5bfea5a1f1f40d8c717ddc70f8bfa113";
const MAXIMUM_APK: u64 = 512 << 20;
pub const SCAN_SPLITS: [&str; 2] = ["base", "config.arm64_v8a"];
const INSTALL_SPLITS: [&str; 4] = ["base", "config.arm64_v8a", "config.xxhdpi", "config.en"];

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
    vec![
        (target_variable("CC", triple), compiler.clone()),
        (target_variable("CXX", triple), cxx),
        (target_variable("AR", triple), archiver),
        (linker_variable(triple), compiler),
    ]
}

pub fn build_natives(
    toolchain: &Path,
    targets: &[(&str, &str)],
    output: &Path,
) -> Result<Vec<(String, PathBuf)>, String> {
    let version = repo::read(&repo::path(&["version.txt"]))?.trim().to_owned();
    let mut environment: Vec<(String, String)> = targets
        .iter()
        .flat_map(|(_, triple)| compiler_environment(toolchain, triple))
        .collect();
    environment.push(("ASTRAL_VERSION".into(), version));
    environment.push(("ASTRAL_COMMIT".into(), commit()));
    if let Some(flags) = crate::pgo::release_rustflags() {
        environment.push(("RUSTFLAGS".into(), flags));
    }
    let profile = repo::rust_profile();
    let mut arguments = strings(&[
        "build",
        "--profile",
        &profile,
        "--quiet",
        "-p",
        "astral-android",
    ]);
    for (_, triple) in targets {
        arguments.extend(strings(&["--target", triple]));
    }
    let borrowed: Vec<(&str, &str)> = environment
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    repo::run_with_env(&repo::path(&[]), &borrowed, "cargo", &arguments)?;
    targets
        .iter()
        .map(|(abi, triple)| {
            let built = repo::path(&["target", triple, &profile, NATIVE_LIBRARY]);
            let directory = output.join(abi);
            std::fs::create_dir_all(&directory).map_err(|error| format!("{abi}: {error}"))?;
            let library = directory.join(NATIVE_LIBRARY);
            files::copy(&built, &library).map_err(|error| format!("{abi}: {error}"))?;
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
            &repo::text(&repo::path(&["packages", "android", "build", "native"])),
        )
        .parse(arguments)?;
    let toolchain = ndk_toolchain(&flags.get("ndk"))?;
    let targets = wanted_abis(&flags.get("abi"));
    for (_, library) in build_natives(&toolchain, &targets, Path::new(&flags.get("output")))? {
        println!("{}", library.display());
    }
    Ok(())
}

pub fn java_home(explicit: &str) -> Result<PathBuf, String> {
    let mut candidates = vec![explicit.to_owned(), environment("JAVA_HOME")];
    if explicit.is_empty() {
        let mut cached = files::glob(
            &PathBuf::from(environment("HOME")).join("Library/Caches/unbound/jdk/*/Contents/Home"),
        );
        cached.reverse();
        candidates.extend(cached.iter().map(|path| repo::text(path)));
    }
    for candidate in candidates {
        if !candidate.is_empty() && Path::new(&candidate).join("bin/java").exists() {
            return std::fs::canonicalize(&candidate).map_err(|error| error.to_string());
        }
        if !explicit.is_empty() {
            break;
        }
    }
    Err("no Java runtime; pass --java-home or set JAVA_HOME to a JDK 21 installation".into())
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
    let directory = repo::path(&["packages", "android", "build", "native"]);
    build_natives(&toolchain, &wanted, &directory)
}

pub fn native_library(abi: &str) -> Result<PathBuf, String> {
    native_libraries("", abi)?
        .into_iter()
        .next()
        .map(|(_, library)| library)
        .ok_or_else(|| format!("astral builds no {NATIVE_LIBRARY} for {abi}"))
}

fn build(arguments: &[String]) -> Result<(), String> {
    let default = repo::text(&repo::path(&["packages", "android", "build", "astral"]));
    let flags = Flags::new("android build")
        .string("abi", "")
        .string("native", "")
        .string("output", &default)
        .string("patcher", "")
        .parse(arguments)?;
    let inputs = apk_inputs(&flags.rest)?;
    if flags.get("patcher").is_empty() != inputs.is_empty() {
        return Err("pass --patcher and the Discord base APK with its splits together".into());
    }
    let natives = native_libraries(&flags.get("native"), &flags.get("abi"))?;
    std::fs::create_dir_all(flags.get("output")).map_err(|error| error.to_string())?;
    let output = std::fs::canonicalize(flags.get("output")).map_err(|error| error.to_string())?;
    let release_module = crate::android_module::build(&natives, &output)?;
    if inputs.is_empty() {
        println!("{}", release_module.display());
        return Ok(());
    }
    let jar = std::fs::canonicalize(flags.get("patcher")).map_err(|error| error.to_string())?;
    let runtime = crate::apk_patcher::runtime(&jar)?;
    let module = sideload_module(&natives, &output)?;
    let mut opened = false;
    for input in &inputs {
        let name = input
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let target = output.join("sideload").join(&name);
        files::copy(input, &target)?;
        if !is_config_split(&name) {
            crate::apk_patcher::embed_loader(&target, &module, MODULE_PACKAGE, &runtime)?;
        }
        opened |= open_phoenix_access(&target)?;
        register_link_scheme(&target)?;
        crate::apk_patcher::seal(&target, &runtime)?;
        println!("{}", target.display());
    }
    let _ = std::fs::remove_dir_all(output.join("sideload-module"));
    if !opened {
        return Err("no split carried the Phoenix host; the access gate was not opened".into());
    }
    Ok(())
}

fn sideload_module(natives: &[(String, PathBuf)], output: &Path) -> Result<PathBuf, String> {
    let arm64: Vec<(String, PathBuf)> = natives
        .iter()
        .filter(|(abi, _)| abi == crate::apk_patcher::SIDELOAD_ABI)
        .cloned()
        .collect();
    if arm64.is_empty() {
        return Err(format!(
            "the patched APKs need the {} library",
            crate::apk_patcher::SIDELOAD_ABI
        ));
    }
    crate::android_module::build(&arm64, &output.join("sideload-module"))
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

fn tracker_get(url: &str) -> Result<ureq::Response, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(600))
        .build();
    let mut last = String::new();
    for attempt in 1..=4u64 {
        match agent.get(url).call() {
            Ok(response) => return Ok(response),
            Err(ureq::Error::Status(code, response)) if code < 500 => {
                return Err(format!(
                    "HTTP {code}: {}",
                    response.into_string().unwrap_or_default()
                ));
            }
            Err(error) => last = error.to_string(),
        }
        if attempt < 4 {
            std::thread::sleep(Duration::from_secs(attempt * attempt * 5));
        }
    }
    Err(last)
}

fn version_code(channel: &str) -> Result<i64, String> {
    let index: Value = tracker_get(&format!("{TRACKER}/index"))
        .map_err(|error| format!("read the Discord APK index: {error}"))?
        .into_string()
        .map_err(|error| error.to_string())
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

fn download_split(code: i64, split: &str, directory: &Path) -> Result<PathBuf, String> {
    let response = tracker_get(&format!("{TRACKER}/download/{code}/{split}"))
        .map_err(|error| format!("download Discord {code} {split}: {error}"))?;
    let mut bytes = Vec::new();
    response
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

pub fn build_tool(name: &str) -> Result<String, String> {
    if let Ok(path) = repo::output(&repo::path(&[]), "which", &strings(&[name])) {
        return Ok(path.trim().to_owned());
    }
    for root in [
        environment("ANDROID_HOME"),
        environment("ANDROID_SDK_ROOT"),
        format!("{}/Library/Android/sdk", environment("HOME")),
    ] {
        if !root.is_empty()
            && let Some(found) =
                files::glob(&PathBuf::from(&root).join("build-tools/*").join(name)).pop()
        {
            return Ok(repo::text(&found));
        }
    }
    Err(format!(
        "{name} was not found; install Android build-tools or put {name} on PATH"
    ))
}

fn verify_apk(apk: &Path) -> Result<(), String> {
    let name = apk
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let bytes = std::fs::read(apk).map_err(|error| format!("{name}: {error}"))?;
    let digests = crate::apk_signing::verify(&bytes)
        .map_err(|error| format!("{name} does not verify: {error}"))?;
    if digests.iter().any(|digest| digest == DISCORD_CERTIFICATE) {
        Ok(())
    } else {
        Err(format!(
            "{name} is not signed by Discord: {}",
            digests.join(", ")
        ))
    }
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
    let default = repo::text(&repo::path(&["packages", "android", "build", "discord"]));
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

fn stub(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("android stub")
        .string("java-home", "")
        .parse(arguments)?;
    let java = java_home(&flags.get("java-home"))?;
    let dex = crate::android_module::build_stub(&java)?;
    println!("{}", dex.display());
    Ok(())
}

fn tools(arguments: &[String]) -> Result<(), String> {
    let default = repo::text(&crate::android_module::tools_cache());
    let flags = Flags::new("android tools")
        .string("output", &default)
        .parse(arguments)?;
    crate::android_module::prefetch(std::path::Path::new(&flags.get("output")))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments.first().map(String::as_str) {
        Some("version") => version(&arguments[1..]),
        Some("build") => build(&arguments[1..]),
        Some("deploy") => deploy(&arguments[1..]),
        Some("download") => download(&arguments[1..]),
        Some("stub") => stub(&arguments[1..]),
        Some("tools") => tools(&arguments[1..]),
        _ => Err(USAGE.into()),
    }
}

const MODULE_PACKAGE: &str = "app.astral.android";

fn open_phoenix_access(apk: &std::path::Path) -> Result<bool, String> {
    let mut archive = crate::ipa_archive::Ipa::open(apk)?;
    let Some(entry) = crate::phoenix::android_access_gate_entry(&mut archive)? else {
        return Ok(false);
    };
    crate::ipa_archive::rewrite(
        apk,
        "phoenix-access",
        |name| {
            if name == entry {
                crate::ipa_archive::Action::Patch(Box::new(
                    crate::phoenix::patch_android_access_gate,
                ))
            } else {
                crate::ipa_archive::Action::Keep
            }
        },
        Vec::new(),
    )?;
    println!("opened Phoenix's access gate in {}", apk.display());
    Ok(true)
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
    let manifest = crate::ipa_archive::Ipa::open(apk)?.read(MANIFEST)?;
    let Some(patched) = crate::axml::add_scheme_filter(&manifest, LINK_ACTIVITY, LINK_SCHEME)?
    else {
        return Ok(());
    };
    crate::ipa_archive::rewrite(
        apk,
        "link-scheme",
        |entry| {
            if entry == MANIFEST {
                let patched = patched.clone();
                crate::ipa_archive::Action::Patch(Box::new(move |_| Ok(patched)))
            } else {
                crate::ipa_archive::Action::Keep
            }
        },
        Vec::new(),
    )?;
    println!("registered {LINK_SCHEME}:// links in {}", apk.display());
    Ok(())
}

const CONFIG_SPLIT_PREFIX: &str = "config.";

pub fn is_config_split(file_name: &str) -> bool {
    file_name.starts_with(CONFIG_SPLIT_PREFIX)
}
