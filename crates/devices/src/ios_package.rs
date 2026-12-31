use std::path::{Path, PathBuf};

use crate::ios_toolchain;
use astral_tools_build::deb_writer::{self, Entry};
use astral_tools_build::files;
use astral_tools_build::flags::{Flags, environment};
use astral_tools_build::repo::{self, strings};
use astral_tools_build::sbom;

const TRIPLE: &str = "aarch64-apple-ios";
pub const MINIMUM_IOS: &str = "16.0";
const UPSTREAM_LLVM: &str = "/usr/lib/llvm-21/bin";
const BUILT_LIBRARY: &str = "libastral_ios.dylib";
pub const DYLIB: &str = "astral.dylib";
const SWAP_PROFILE: &str = "swap";
const SYMBOLS: &str = "astral.dylib.dSYM";
const PACKAGE_NAME: &str = "app.astral.ios";
const ROOTLESS_PREFIX: &str = "var/jb";
pub const TWEAK_DIRECTORY: &str = "Library/MobileSubstrate/DynamicLibraries";
const RESOURCE_DIRECTORY: &str = "usr/lib/astral";

const ARCHITECTURES: [(&str, &str); 2] =
    [("iphoneos-arm64", ROOTLESS_PREFIX), ("iphoneos-arm64e", "")];

pub fn output_directory() -> PathBuf {
    repo::path(&["apps", "ios", "packages"])
}

pub fn symbols_path() -> PathBuf {
    repo::path(&["target", TRIPLE, &repo::rust_profile(), SYMBOLS])
}

fn linux_environment(minimum_ios: &str) -> Result<Vec<(String, String)>, String> {
    let clang = ios_toolchain::clang(minimum_ios)?;
    let sdk = repo::text(&ios_toolchain::sdk()?);
    let archiver = repo::text(&ios_toolchain::toolchain_bin()?.join("llvm-ar"));
    let flags = clang.arguments.join(" ");
    let cxx = clang.program.replace("clang", "clang++");
    Ok(vec![
        ("IOS_CLANG".into(), clang.program.clone()),
        ("IOS_AR".into(), archiver.clone()),
        ("SDKROOT".into(), sdk),
        ("CC_aarch64_apple_ios".into(), clang.program.clone()),
        ("CXX_aarch64_apple_ios".into(), cxx),
        ("AR_aarch64_apple_ios".into(), archiver),
        ("CFLAGS_aarch64_apple_ios".into(), flags.clone()),
        ("CXXFLAGS_aarch64_apple_ios".into(), flags),
        (
            "CARGO_TARGET_AARCH64_APPLE_IOS_LINKER".into(),
            clang.program,
        ),
    ])
}

fn add_linux_link_flags(
    variables: &mut Vec<(String, String)>,
    minimum_ios: &str,
) -> Result<(), String> {
    let link_flags: Vec<String> = ios_toolchain::clang(minimum_ios)?
        .arguments
        .iter()
        .map(|argument| format!("-Clink-arg={argument}"))
        .collect();
    let link_flags = link_flags.join(" ");

    repo::add_rustflags(variables, &link_flags);

    Ok(())
}

fn version_variables(package_version: &str) -> Vec<(String, String)> {
    vec![
        ("ASTRAL_COMMIT".into(), crate::android::commit()),
        ("ASTRAL_PACKAGE_VERSION".into(), package_version.to_owned()),
    ]
}

fn package_version() -> Result<String, String> {
    Ok(repo::read(&repo::path(&["version.txt"]))?.trim().to_owned())
}

fn build_library(package_version: &str) -> Result<PathBuf, String> {
    cross_build(
        "astral-ios",
        MINIMUM_IOS,
        BUILT_LIBRARY,
        version_variables(package_version),
    )
}

pub fn swap_dylib(features: &[&str]) -> Result<PathBuf, String> {
    let built = cross_build_with_profile(
        "astral-ios",
        MINIMUM_IOS,
        BUILT_LIBRARY,
        SWAP_PROFILE,
        version_variables(&package_version()?),
        features,
    )?;
    let dylib = built.with_file_name(DYLIB);
    files::copy(&built, &dylib)?;
    ios_toolchain::sign_ad_hoc(&dylib, None)?;
    Ok(dylib)
}

pub fn cross_build(
    package: &str,
    minimum_ios: &str,
    artifact: &str,
    variables: Vec<(String, String)>,
) -> Result<PathBuf, String> {
    cross_build_with_profile(
        package,
        minimum_ios,
        artifact,
        &repo::rust_profile(),
        variables,
        &[],
    )
}

fn cross_build_with_profile(
    package: &str,
    minimum_ios: &str,
    artifact: &str,
    profile: &str,
    mut variables: Vec<(String, String)>,
    features: &[&str],
) -> Result<PathBuf, String> {
    let (name, value) = repo::PHONE_FEATURES;
    variables.push((name.into(), value.into()));
    variables.push(("IPHONEOS_DEPLOYMENT_TARGET".into(), minimum_ios.to_owned()));

    if !cfg!(target_os = "macos") {
        variables.extend(linux_environment(minimum_ios)?);
        add_linux_link_flags(&mut variables, minimum_ios)?;
    }

    let mut arguments = strings(&[
        "build",
        "--profile",
        profile,
        "--quiet",
        "--target",
        TRIPLE,
        "-p",
        package,
    ]);

    for feature in features {
        arguments.extend(strings(&["--features", feature]));
    }

    if let Some((std, panic)) = repo::release_std(profile) {
        arguments.push(std.to_owned());
        repo::add_rustflags(&mut variables, panic);
    }

    if repo::auditable() {
        variables.push(sbom::embedded(package, TRIPLE)?);
    }

    let borrowed: Vec<(&str, &str)> = variables
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    repo::run_with_env(&repo::path(&[]), &borrowed, "cargo", &arguments)?;
    Ok(repo::path(&["target", TRIPLE, profile, artifact]))
}

fn tool(name: &str) -> Result<String, String> {
    if cfg!(target_os = "macos") {
        return Ok(name.to_owned());
    }

    let upstream = Path::new(UPSTREAM_LLVM);
    [
        ios_toolchain::toolchain_bin()?.join(name),
        upstream.join(name),
        upstream.join(format!("llvm-{name}")),
    ]
    .into_iter()
    .find(|candidate| candidate.is_file())
    .map(|found| repo::text(&found))
    .ok_or_else(|| format!("no {name} in the iOS toolchain or {UPSTREAM_LLVM}"))
}

fn prepare_dylib(built: &Path, work: &Path) -> Result<PathBuf, String> {
    let dylib = work.join(DYLIB);
    files::copy(built, &dylib)?;
    let symbols = symbols_path();

    if symbols.exists() {
        std::fs::remove_dir_all(&symbols).map_err(|error| error.to_string())?;
    }

    repo::run(
        work,
        &tool("dsymutil")?,
        &[repo::text(&dylib), "-o".into(), repo::text(&symbols)],
    )?;
    let unstripped = std::fs::read(&dylib).map_err(|error| error.to_string())?;
    let stripped = astral_tools_build::macho_strip::strip_local_symbols(&unstripped)
        .map_err(|error| format!("Failed to strip {}: {error}", dylib.display()))?;
    std::fs::write(&dylib, stripped).map_err(|error| error.to_string())?;
    ios_toolchain::sign_ad_hoc(&dylib, None)?;
    Ok(dylib)
}

fn payload(dylib: &Path, resources: &Path) -> Result<Vec<Entry>, String> {
    let filter = repo::path(&["apps", "ios", "astral.plist"]);
    let mut entries = deb_writer::with_prefix(
        TWEAK_DIRECTORY,
        vec![
            Entry {
                path: DYLIB.into(),
                contents: Some(
                    std::fs::read(dylib)
                        .map_err(|error| format!("{}: {error}", dylib.display()))?,
                ),
                executable: true,
            },
            Entry {
                path: "astral.plist".into(),
                contents: Some(
                    std::fs::read(&filter)
                        .map_err(|error| format!("{}: {error}", filter.display()))?,
                ),
                executable: false,
            },
        ],
    );
    entries.extend(deb_writer::with_prefix(
        RESOURCE_DIRECTORY,
        deb_writer::tree(resources)?,
    ));
    Ok(entries)
}

fn installed_kilobytes(entries: &[Entry]) -> usize {
    entries
        .iter()
        .filter_map(|entry| entry.contents.as_ref())
        .map(|contents| contents.len().div_ceil(1024))
        .sum()
}

fn control(architecture: &str, version: &str, entries: &[Entry]) -> Result<Vec<u8>, String> {
    let template = repo::read(&repo::path(&["apps", "ios", "control"]))?;
    let mut lines: Vec<String> = template
        .lines()
        .filter(|line| !line.starts_with("Version:") && !line.starts_with("Architecture:"))
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .collect();
    lines.push(format!("Architecture: {architecture}"));
    lines.push(format!("Version: {version}"));
    lines.push(format!("Installed-Size: {}", installed_kilobytes(entries)));
    Ok(format!("{}\n", lines.join("\n")).into_bytes())
}

fn timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

fn write_debs(dylib: &Path, resources: &Path, version: &str) -> Result<Vec<PathBuf>, String> {
    let directory = output_directory();
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let modified = timestamp();
    let mut written = Vec::new();

    for (architecture, prefix) in ARCHITECTURES {
        let data = deb_writer::with_prefix(prefix, payload(dylib, resources)?);
        let control_entries = vec![Entry {
            path: "control".into(),
            contents: Some(control(architecture, version, &data)?),
            executable: false,
        }];
        let path = directory.join(format!("{PACKAGE_NAME}_{version}_{architecture}.deb"));
        let bytes = deb_writer::deb(&control_entries, &data, modified)?;
        std::fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        written.push(path);
    }

    Ok(written)
}

const SWIFT_FRAMEWORK: &str =
    "/System/Library/Frameworks/FoundationModels.framework/FoundationModels";

/// A release must carry the Swift part, without which `astral.ai` says every iPhone is too old.
pub fn check_swift_part(dylib: &[u8], profile: &str) -> Result<(), String> {
    if profile != repo::RELEASE_PROFILE
        || astral_tools_build::macho::parse(dylib)?.loads_dylib(SWIFT_FRAMEWORK)
    {
        return Ok(());
    }

    Err(
        "this release has no Swift part, so astral.ai would never work: set ASTRAL_SWIFT_LIBRARY to the library crates/ios-swift builds on a Mac"
            .into(),
    )
}

pub fn build(suffix: &str) -> Result<Vec<PathBuf>, String> {
    let version = format!("{}{suffix}", package_version()?);
    let built = build_library(&version)?;
    let library = std::fs::read(&built).map_err(|error| format!("{}: {error}", built.display()))?;
    check_swift_part(&library, &repo::rust_profile())?;
    let work = repo::path(&["target", TRIPLE, &repo::rust_profile(), "package"]);

    if work.exists() {
        std::fs::remove_dir_all(&work).map_err(|error| error.to_string())?;
    }

    std::fs::create_dir_all(&work).map_err(|error| error.to_string())?;
    let dylib = prepare_dylib(&built, &work)?;
    let resources = work.join("resources");
    crate::stage::stage_resources(&resources)?;
    write_debs(&dylib, &resources, &version)
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("ios-package")
        .string("suffix", &environment("PACKAGE_SUFFIX"))
        .parse(arguments)?;

    for deb in build(&flags.get("suffix"))? {
        println!("{}", deb.display());
    }

    Ok(())
}
