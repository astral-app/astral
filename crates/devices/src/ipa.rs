use std::path::{Path, PathBuf};

use crate::app_icons;
use crate::device;
use crate::ipa_groups::{self as groups, REQUIRED_EXTENSIONS};
use crate::stage;
use astral_tools_build::asset_catalog::AssetCatalog;
use astral_tools_build::files;
use astral_tools_build::flags::Flags;
use astral_tools_build::ipa_archive::{self as archive, Action, Addition, Ipa};
use astral_tools_build::ipa_inject;
use astral_tools_build::macho;
use astral_tools_build::repo;

pub const URL_SCHEME: &str = "astral";
const USAGE: &str = "usage: astral build-ipa --ipa <decrypted Discord.ipa> [--deb <astral.deb>] [--output <astral.ipa>] [--build-suffix <n>] [--slim] [--open-tables] [--slim-output <astral-slim.ipa>] [--packed-from <earlier astral.ipa>]";

pub fn loads_astral(ipa_path: &Path) -> Result<bool, String> {
    let mut ipa = Ipa::open(ipa_path)?;
    let app = ipa.app()?;
    let info = ipa.info(&app)?;
    let executable = ipa.read(&format!(
        "{app}{}",
        archive::text(&info, "CFBundleExecutable")
    ))?;
    let file = macho::parse(&executable)?;

    Ok(file
        .loaded_dylibs()
        .iter()
        .any(|library| library.ends_with("/astral.dylib")))
}

pub struct HostApp {
    pub identifier: String,
    pub version: String,
    pub build: String,
}

pub fn host_app(ipa_path: &Path) -> Result<HostApp, String> {
    let mut ipa = Ipa::open(ipa_path)?;
    let app = ipa.app()?;
    let info = ipa.info(&app)?;

    let host = HostApp {
        identifier: archive::text(&info, "CFBundleIdentifier"),
        version: archive::text(&info, "CFBundleShortVersionString"),
        build: archive::text(&info, "CFBundleVersion"),
    };

    if host.identifier.is_empty() || host.version.is_empty() || host.build.is_empty() {
        return Err(
            "the app lacks CFBundleIdentifier, CFBundleShortVersionString or CFBundleVersion"
                .into(),
        );
    }

    Ok(host)
}

pub fn stamp_extension_info(info: &mut plist::Dictionary, host: &HostApp) {
    info.insert(
        "CFBundleShortVersionString".into(),
        host.version.clone().into(),
    );
    info.insert("CFBundleVersion".into(), host.build.clone().into());
}

pub const ORIGINAL_BUILD_KEY: &str = "AstralDiscordBuild";

pub fn stamp_build_info(info: &mut plist::Dictionary, suffix: &str) {
    let original = archive::text(info, "CFBundleVersion");

    if original.is_empty() || suffix.is_empty() {
        return;
    }

    info.insert(ORIGINAL_BUILD_KEY.into(), original.clone().into());
    info.insert(
        "CFBundleVersion".into(),
        format!("{original}.{suffix}").into(),
    );
}

pub const ORIGINAL_VERSION_KEY: &str = "AstralDiscordVersion";

pub fn stamp_version_info(info: &mut plist::Dictionary, astral_version: &str) {
    let original = archive::text(info, "CFBundleShortVersionString");

    if original.is_empty() || astral_version.is_empty() || original.contains('_') {
        return;
    }

    info.insert(ORIGINAL_VERSION_KEY.into(), original.clone().into());
    info.insert(
        "CFBundleShortVersionString".into(),
        format!("{original}_{astral_version}").into(),
    );
}

pub fn stamp_build(ipa_path: &Path, suffix: &str, astral_version: &str) -> Result<(), String> {
    let mut ipa = Ipa::open(ipa_path)?;
    let app = ipa.app()?;
    let info_path = format!("{app}Info.plist");
    let data = ipa.read(&info_path)?;
    let mut info = archive::read_plist(&data)?;
    stamp_build_info(&mut info, suffix);
    stamp_version_info(&mut info, astral_version);
    let encoded = archive::write_plist(info, archive::is_binary_plist(&data))?;
    drop(ipa);

    archive::rewrite(
        ipa_path,
        "build-number",
        |name| {
            if name != info_path {
                return Action::Keep;
            }

            let encoded = encoded.clone();
            Action::Patch(Box::new(move |_| Ok(encoded)))
        },
        Vec::new(),
    )
}

pub fn bundle_identifier(ipa_path: &Path) -> Result<String, String> {
    let mut ipa = Ipa::open(ipa_path)?;
    let app = ipa.app()?;
    let identifier = archive::text(&ipa.info(&app)?, "CFBundleIdentifier");

    if identifier.is_empty() {
        return Err("the app has no CFBundleIdentifier".into());
    }

    Ok(identifier)
}

pub fn add_url_scheme(ipa_path: &Path, scheme: &str) -> Result<(), String> {
    let mut ipa = Ipa::open(ipa_path)?;
    let app = ipa.app()?;
    let info_path = format!("{app}Info.plist");
    let data = ipa.read(&info_path)?;
    let mut info = archive::read_plist(&data)?;

    if !archive::ensure_url_scheme(&mut info, scheme) {
        return Ok(());
    }

    let encoded = archive::write_plist(info, archive::is_binary_plist(&data))?;
    drop(ipa);

    archive::rewrite(
        ipa_path,
        "url-scheme",
        |name| {
            if name != info_path {
                return Action::Keep;
            }

            let encoded = encoded.clone();
            Action::Patch(Box::new(move |_| Ok(encoded)))
        },
        Vec::new(),
    )
}

pub const BACKGROUND_TASK: &str = astral_base::refresh_task::IDENTIFIER;
pub const CONTINUED_TASK: &str = astral_base::refresh_task::CONTINUED_IDENTIFIER;
pub const PERMITTED_TASKS: &str = "BGTaskSchedulerPermittedIdentifiers";
pub const INTENTS_SUPPORTED: &str = "INIntentsSupported";
pub const NOTIFICATION_INTENT: &str = "AstralShowNotificationIntent";
pub const INTENT_DEFINITION: &str = "astral.intentdefinition";
const BACKGROUND_FETCH_MODE: &str = "fetch";
const LOCAL_NETWORK_USAGE: &str = "astral finds the addon studio's dev bridge on your network.";

fn push_missing(info: &mut plist::Dictionary, key: &str, value: &str) -> bool {
    if !info
        .get(key)
        .is_some_and(|existing| existing.as_array().is_some())
    {
        info.insert(key.into(), plist::Value::Array(Vec::new()));
    }

    let Some(list) = info.get_mut(key).and_then(plist::Value::as_array_mut) else {
        return false;
    };

    if list
        .iter()
        .any(|existing| existing.as_string() == Some(value))
    {
        return false;
    }

    list.push(plist::Value::String(value.into()));
    true
}

pub fn add_info_entries(ipa_path: &Path) -> Result<(), String> {
    let mut ipa = Ipa::open(ipa_path)?;
    let app = ipa.app()?;
    let info_path = format!("{app}Info.plist");
    let data = ipa.read(&info_path)?;
    let mut info = archive::read_plist(&data)?;
    let refresh_added = push_missing(&mut info, PERMITTED_TASKS, BACKGROUND_TASK);
    let work_added = push_missing(&mut info, PERMITTED_TASKS, CONTINUED_TASK);
    let task_added = refresh_added || work_added;
    let mode_added = push_missing(&mut info, "UIBackgroundModes", BACKGROUND_FETCH_MODE);
    let bonjour_added = push_missing(
        &mut info,
        "NSBonjourServices",
        crate::bonjour::BRIDGE_SERVICE,
    );
    let intent_added = push_missing(&mut info, INTENTS_SUPPORTED, NOTIFICATION_INTENT);
    let usage_added = !info.contains_key("NSLocalNetworkUsageDescription");

    if usage_added {
        info.insert(
            "NSLocalNetworkUsageDescription".into(),
            plist::Value::String(LOCAL_NETWORK_USAGE.into()),
        );
    }

    if !task_added && !mode_added && !bonjour_added && !intent_added && !usage_added {
        return Ok(());
    }

    let encoded = archive::write_plist(info, archive::is_binary_plist(&data))?;
    drop(ipa);

    archive::rewrite(
        ipa_path,
        "info-entries",
        |name| {
            if name != info_path {
                return Action::Keep;
            }

            let encoded = encoded.clone();
            Action::Patch(Box::new(move |_| Ok(encoded)))
        },
        Vec::new(),
    )
}

pub fn add_intent_definition(ipa_path: &Path) -> Result<(), String> {
    let mut ipa = Ipa::open(ipa_path)?;
    let name = format!("{}{INTENT_DEFINITION}", ipa.app()?);
    let present = ipa.has(&name);
    drop(ipa);

    if present {
        return Ok(());
    }

    let source = repo::path(&["apps", "ios", "intents", INTENT_DEFINITION]);
    let definition =
        std::fs::read(&source).map_err(|error| format!("{}: {error}", source.display()))?;

    archive::rewrite(
        ipa_path,
        "intent-definition",
        |_| Action::Keep,
        vec![Addition {
            name,
            data: definition,
            mode: 0o644,
        }],
    )
}

pub const ALTERNATE_ICONS: [&str; 2] = ["AstralIcon", "AstralMidnightIcon"];
const PHONE_SIZES: [&str; 2] = ["60x60@2x", "60x60@3x"];
const PAD_SIZES: [&str; 2] = ["76x76@2x~ipad", "83.5x83.5@2x~ipad"];

fn icon_entry(name: &str, files: &[String]) -> plist::Value {
    let mut entry = plist::Dictionary::new();
    entry.insert(
        "CFBundleIconFiles".into(),
        plist::Value::Array(files.iter().cloned().map(plist::Value::String).collect()),
    );
    entry.insert("CFBundleIconName".into(), plist::Value::String(name.into()));
    entry.insert("UIPrerenderedIcon".into(), plist::Value::Boolean(false));

    plist::Value::Dictionary(entry)
}

fn dictionary_at<'a>(
    parent: &'a mut plist::Dictionary,
    key: &str,
) -> Option<&'a mut plist::Dictionary> {
    if !parent
        .get(key)
        .is_some_and(|value| value.as_dictionary().is_some())
    {
        parent.insert(
            key.into(),
            plist::Value::Dictionary(plist::Dictionary::new()),
        );
    }

    parent
        .get_mut(key)
        .and_then(plist::Value::as_dictionary_mut)
}

pub fn add_icon_entries(info: &mut plist::Dictionary) {
    for (key, stems) in [
        ("CFBundleIcons", vec!["60x60"]),
        ("CFBundleIcons~ipad", vec!["60x60", "76x76", "83.5x83.5"]),
    ] {
        let Some(alternates) = dictionary_at(info, key)
            .and_then(|icons| dictionary_at(icons, "CFBundleAlternateIcons"))
        else {
            continue;
        };

        for name in ALTERNATE_ICONS {
            let files: Vec<String> = stems.iter().map(|stem| format!("{name}{stem}")).collect();
            alternates.insert(name.into(), icon_entry(name, &files));
        }
    }
}

fn with_app_icons(discord: Vec<u8>, icons: &Path) -> Result<Vec<u8>, String> {
    let icons = std::fs::read(icons).map_err(|error| format!("{}: {error}", icons.display()))?;
    let mut catalog = AssetCatalog::read(discord)?;
    catalog.add(&AssetCatalog::read(icons)?)?;

    catalog.write()
}

pub fn add_alternate_icons(ipa_path: &Path) -> Result<(), String> {
    let mut ipa = Ipa::open(ipa_path)?;
    let app = ipa.app()?;
    let info_path = format!("{app}Info.plist");
    let data = ipa.read(&info_path)?;
    let mut info = archive::read_plist(&data)?;
    add_icon_entries(&mut info);
    let encoded = archive::write_plist(info, archive::is_binary_plist(&data))?;
    let source = repo::root()?.join("apps/ios/app-icons");
    let catalog_path = format!("{app}Assets.car");
    let catalog = with_app_icons(ipa.read(&catalog_path)?, &source.join(app_icons::CATALOG))?;
    drop(ipa);
    let mut additions = Vec::new();

    for name in ALTERNATE_ICONS {
        for size in PHONE_SIZES.iter().chain(PAD_SIZES.iter()) {
            let file = format!("{name}{size}.png");
            let data =
                std::fs::read(source.join(&file)).map_err(|error| format!("{file}: {error}"))?;
            additions.push(archive::Addition {
                name: format!("{app}{file}"),
                mode: 0o644,
                data,
            });
        }
    }

    archive::rewrite(
        ipa_path,
        "alternate-icons",
        |name| {
            let new = if name == info_path {
                encoded.clone()
            } else if name == catalog_path {
                catalog.clone()
            } else {
                return Action::Keep;
            };

            Action::Patch(Box::new(move |_| Ok(new)))
        },
        additions,
    )
}

const EXTENSION_MINIMUM_IOS: &str = "15.0";
const EXTENSION_EXECUTABLE: &str = "OpenInAstral";
const EXTENSION_EXPLICIT_FOLDER: &str = "_locales";
const IPHONE: i64 = 1;
const IPAD: i64 = 2;

fn extension_source() -> PathBuf {
    repo::path(&["apps", "ios", "extensions", "OpenInAstral", "Extension"])
}

fn extension_info(host: &HostApp) -> Result<plist::Dictionary, String> {
    let mut info = archive::read_plist_file(&extension_source().join("Info.plist"))?;

    for (key, value) in [
        ("CFBundleDevelopmentRegion", "en"),
        ("CFBundleExecutable", EXTENSION_EXECUTABLE),
        ("CFBundleInfoDictionaryVersion", "6.0"),
        ("CFBundleName", EXTENSION_EXECUTABLE),
        ("CFBundleDisplayName", EXTENSION_EXECUTABLE),
        ("CFBundlePackageType", "XPC!"),
        ("MinimumOSVersion", EXTENSION_MINIMUM_IOS),
        ("DTPlatformName", "iphoneos"),
    ] {
        info.insert(key.into(), value.into());
    }

    info.insert(
        "CFBundleIdentifier".into(),
        format!("{}.{EXTENSION_EXECUTABLE}", host.identifier).into(),
    );
    info.insert(
        "CFBundleSupportedPlatforms".into(),
        plist::Value::Array(vec!["iPhoneOS".into()]),
    );
    info.insert(
        "UIDeviceFamily".into(),
        plist::Value::Array(vec![IPHONE.into(), IPAD.into()]),
    );
    stamp_extension_info(&mut info, host);

    Ok(info)
}

fn copy_folder(source: &Path, destination: &Path) -> Result<(), String> {
    let entries =
        std::fs::read_dir(source).map_err(|error| format!("{}: {error}", source.display()))?;

    for entry in entries.flatten() {
        let path = entry.path();
        let target = destination.join(entry.file_name());

        if path.is_dir() {
            copy_folder(&path, &target)?;
        } else {
            files::copy(&path, &target)?;
        }
    }

    Ok(())
}

fn copy_extension_resources(resources: &Path, appex: &Path) -> Result<(), String> {
    let entries = std::fs::read_dir(resources)
        .map_err(|error| format!("{}: {error}", resources.display()))?;

    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();

        if path.is_dir() && name != EXTENSION_EXPLICIT_FOLDER {
            copy_extension_resources(&path, appex)?;
        } else if path.is_dir() {
            copy_folder(&path, &appex.join(&name))?;
        } else {
            files::copy(&path, &appex.join(&name))?;
        }
    }

    Ok(())
}

pub fn extension(arguments: &[String]) -> Result<(), String> {
    let flags = astral_tools_build::flags::Flags::new("extension")
        .string("output", "")
        .string("bundle-id", "com.hammerandchisel.discord")
        .parse(arguments)?;
    let output = flags.get("output");

    if output.is_empty() {
        return Err(
            "usage: astral extension --output <directory> [--bundle-id <host bundle id>]".into(),
        );
    }

    let host = HostApp {
        identifier: flags.get("bundle-id"),
        version: "0".into(),
        build: "0".into(),
    };

    let built = build_open_in_astral(Path::new(&output), &host)?;
    println!("{}", built.display());

    Ok(())
}

pub fn build_open_in_astral(work: &Path, host: &HostApp) -> Result<PathBuf, String> {
    let source = extension_source();
    let appex = work.join("OpenInAstral-build").join(groups::OPEN_IN_ASTRAL);

    if appex.exists() {
        std::fs::remove_dir_all(&appex).map_err(|error| format!("{}: {error}", appex.display()))?;
    }

    std::fs::create_dir_all(&appex).map_err(|error| format!("{}: {error}", appex.display()))?;
    astral_tools_build::extension_logic::build()?;
    let built = crate::ios_package::cross_build(
        "open-in-astral",
        EXTENSION_MINIMUM_IOS,
        EXTENSION_EXECUTABLE,
        Vec::new(),
    )
    .map_err(|error| format!("building OpenInAstral.appex failed: {error}"))?;
    let executable = appex.join(EXTENSION_EXECUTABLE);
    std::fs::copy(&built, &executable)
        .map_err(|error| format!("{}: {error}", executable.display()))?;
    copy_extension_resources(&source.join("Resources"), &appex)?;
    let info = archive::write_plist(extension_info(host)?, true)?;
    std::fs::write(appex.join("Info.plist"), info)
        .map_err(|error| format!("{}: {error}", appex.display()))?;
    crate::ios_toolchain::sign_ad_hoc(&appex.join(EXTENSION_EXECUTABLE), None)?;

    Ok(appex)
}

fn absolute(path: &str) -> Result<PathBuf, String> {
    std::path::absolute(path).map_err(|error| error.to_string())
}

fn patch_phoenix(data: Vec<u8>, open_tables: bool) -> Result<Vec<u8>, String> {
    let mut data = astral_tools_build::phoenix::patch_access_gate(data)?;

    if open_tables {
        astral_core::diagnostics::open_tables::open(&mut data)?;
    }

    Ok(data)
}

fn open_phoenix_access(ipa_path: &Path, open_tables: bool) -> Result<(), String> {
    let mut ipa = Ipa::open(ipa_path)?;
    let app = ipa.app()?;
    let framework = format!("{app}Frameworks/PhoenixFatClient.framework/PhoenixFatClient");

    if !ipa.has(&framework) {
        return Err(format!(
            "{} has no PhoenixFatClient.framework; astral needs a Discord build that ships Phoenix (357 or newer, TestFlight first)",
            ipa_path.display()
        ));
    }

    archive::rewrite(
        ipa_path,
        "phoenix-access",
        |name| {
            if name == framework {
                Action::Patch(Box::new(move |data| patch_phoenix(data, open_tables)))
            } else {
                Action::Keep
            }
        },
        Vec::new(),
    )
}

struct Source<'a> {
    ipa: &'a Path,
    deb: &'a Path,
    extension: &'a Path,
    build_suffix: &'a str,
    packed_from: Option<&'a Path>,
    open_tables: bool,
}

fn assemble(source: &Source, destination: &Path, slim: bool) -> Result<(), String> {
    let Source {
        ipa,
        deb,
        extension,
        build_suffix,
        packed_from,
        open_tables,
    } = *source;
    let work = repo::scratch()?;
    let bundle = work.0.join("astral.bundle");
    stage::stage_resources(&bundle)?;
    let built = work.0.join("astral.ipa");
    files::copy(ipa, &built)?;
    let source_entries = groups::drop_push_extension(&built)
        .map_err(|error| format!("removing the push extension failed: {error}"))?;
    open_phoenix_access(&built, open_tables)?;

    if slim {
        let slimmed = astral_tools_build::ipa_slim::slim(&built)
            .map_err(|error| format!("removing React Native's files failed: {error}"))?;
        println!(
            "removed {} files Phoenix never loads ({:.1} MB)",
            slimmed.dropped,
            slimmed.bytes as f64 / 1_000_000.0
        );
    }

    let package =
        std::fs::read(deb).map_err(|error| format!("Failed to read {}: {error}", deb.display()))?;
    ipa_inject::inject(&built, &package, &bundle, ipa_inject::sign_ad_hoc)
        .map_err(|error| format!("injecting astral failed: {error}"))?;
    add_url_scheme(&built, URL_SCHEME)
        .map_err(|error| format!("registering astral's URL scheme failed: {error}"))?;
    add_alternate_icons(&built)
        .map_err(|error| format!("adding astral's app icons failed: {error}"))?;
    add_info_entries(&built)
        .map_err(|error| format!("registering astral's background refresh failed: {error}"))?;
    add_intent_definition(&built)
        .map_err(|error| format!("adding astral's shortcut action failed: {error}"))?;
    let astral_version =
        astral_tools_build::deb_reader::control_field(&package, "Version")?.unwrap_or_default();
    stamp_build(&built, build_suffix, &astral_version)
        .map_err(|error| format!("stamping the version failed: {error}"))?;
    groups::add_open_in_astral(&built, extension)?;
    groups::add_extension_manifest(&built, &source_entries, &REQUIRED_EXTENSIONS)
        .map_err(|error| format!("recording required app extensions failed: {error}"))?;
    let remap = groups::build_group_remap(&work.0)?;
    groups::add_group_remap(&built, &remap, ipa_inject::sign_ad_hoc)?;
    groups::validate_ipa_group_wiring(&built)?;
    groups::validate_ipa_extensions(
        &source_entries,
        &archive::entries(&built)?,
        &REQUIRED_EXTENSIONS,
    )?;
    let sizes = astral_tools_build::ipa_recompress::recompress(&built, packed_from)
        .map_err(|error| format!("recompressing the IPA failed: {error}"))?;
    println!(
        "recompressed the IPA from {:.1} MB to {:.1} MB, {} files taken over from an earlier one",
        sizes.before as f64 / 1_000_000.0,
        sizes.after as f64 / 1_000_000.0,
        sizes.reused
    );
    files::copy(&built, destination)?;
    println!("created {}", destination.display());

    Ok(())
}

/// Builds one IPA for each destination, all at once, around a single build of the Safari extension.
pub fn build(
    ipa: &Path,
    deb: &Path,
    destinations: &[(PathBuf, bool)],
    build_suffix: &str,
    packed_from: Option<&Path>,
    open_tables: bool,
) -> Result<(), String> {
    if loads_astral(ipa)? {
        return Err("the IPA already loads astral.dylib; use a clean Discord IPA".into());
    }

    let work = repo::scratch()?;
    let extension = build_open_in_astral(&work.0, &host_app(ipa)?)?;

    let source = Source {
        ipa,
        deb,
        extension: &extension,
        build_suffix,
        packed_from,
        open_tables,
    };

    std::thread::scope(|scope| {
        let builds: Vec<_> = destinations
            .iter()
            .map(|(destination, slim)| scope.spawn(|| assemble(&source, destination, *slim)))
            .collect();

        builds.into_iter().try_for_each(|build| {
            build
                .join()
                .unwrap_or_else(|_| Err("building the IPA panicked".into()))
        })
    })
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("build-ipa")
        .string("ipa", "")
        .string("deb", "")
        .string("output", &repo::text(&repo::path(&["astral.ipa"])))
        .string("build-suffix", "")
        .boolean("slim")
        .boolean("open-tables")
        .string("slim-output", "")
        .string("packed-from", "")
        .parse(arguments)?;
    let ipa = flags.get("ipa");

    if ipa.is_empty() {
        return Err(USAGE.into());
    }

    if !Path::new(&ipa).exists() {
        return Err(format!("IPA not found: {ipa}"));
    }

    let deb = match flags.get("deb") {
        deb if deb.is_empty() => device::newest_deb()?,
        deb => absolute(&deb)?,
    };

    let mut destinations = vec![(absolute(&flags.get("output"))?, flags.flag("slim"))];
    let slim_output = flags.get("slim-output");

    if !slim_output.is_empty() {
        destinations.push((absolute(&slim_output)?, true));
    }

    let packed_from = Some(flags.get("packed-from")).filter(|path| !path.is_empty());

    build(
        &absolute(&ipa)?,
        &deb,
        &destinations,
        &flags.get("build-suffix"),
        packed_from.as_deref().map(Path::new),
        flags.flag("open-tables"),
    )
}
