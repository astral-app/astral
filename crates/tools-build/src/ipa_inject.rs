use std::collections::BTreeSet;
use std::path::Path;

use plist::{Dictionary, Value};

use crate::deb_reader;
use crate::deb_writer;
use crate::ipa_archive::{self as archive, Action, Addition, Ipa};
use crate::macho;

const FRAMEWORKS_RPATH: &str = "@executable_path/Frameworks";
const WATCH_FOLDERS: [&str; 3] = ["Watch", "WatchKit", "com.apple.WatchPlaceholder"];
const BUNDLE_FOLDER: &str = "astral.bundle";
const EXECUTABLE_MODE: u32 = 0o755;
const FILE_MODE: u32 = 0o644;

pub type Signer = fn(&[u8], Option<&Dictionary>) -> Result<Vec<u8>, String>;

struct Layout {
    app: String,
    info: String,
    main: String,
    binaries: BTreeSet<String>,
    dropped: Vec<String>,
}

const FALLBACK_IDENTIFIER: &str = "app.astral.binary";

pub fn sign_ad_hoc(data: &[u8], entitlements: Option<&Dictionary>) -> Result<Vec<u8>, String> {
    let options = crate::adhoc_sign::SignOptions {
        identifier: FALLBACK_IDENTIFIER,
        entitlements,
        keep_existing: true,
        ..Default::default()
    };

    crate::adhoc_sign::sign(data, &options)
}

fn is_hidden(app: &str, name: &str) -> bool {
    name.strip_prefix(app)
        .is_some_and(|relative| relative.split('/').any(|part| part.starts_with('.')))
}

fn bundle_executable(ipa: &mut Ipa, info_path: &str) -> Option<String> {
    let folder = info_path.strip_suffix("Info.plist")?;
    let info = archive::read_plist(&ipa.read(info_path).ok()?).ok()?;
    let executable = archive::text(&info, "CFBundleExecutable");

    (!executable.is_empty()).then(|| format!("{folder}{executable}"))
}

fn is_top_extension(app: &str, folder: &str) -> bool {
    folder.strip_prefix(app).is_some_and(|relative| {
        relative.trim_end_matches('/').split('/').count() == 2 && relative.ends_with(".appex/")
    })
}

fn layout(ipa: &mut Ipa, dylibs: &[String]) -> Result<Layout, String> {
    let app = ipa.app()?;
    let info = format!("{app}Info.plist");
    let executable = archive::text(&ipa.info(&app)?, "CFBundleExecutable");

    if executable.is_empty() {
        return Err("the app has no CFBundleExecutable".into());
    }

    let main = format!("{app}{executable}");

    if macho::is_encrypted(&ipa.read(&main)?) {
        return Err(format!("{main} is encrypted; use a decrypted IPA"));
    }

    let mut dropped: Vec<String> = WATCH_FOLDERS
        .iter()
        .map(|folder| format!("{app}{folder}"))
        .collect();
    dropped.extend(
        dylibs
            .iter()
            .map(|dylib| format!("{app}Frameworks/{dylib}")),
    );
    dropped.push(format!("{app}{BUNDLE_FOLDER}/"));
    let names = ipa.ordered_names()?;
    let mut binaries = BTreeSet::new();

    for info_path in names.iter().filter(|name| {
        name.starts_with(&app)
            && (name.ends_with(".appex/Info.plist") || name.ends_with(".framework/Info.plist"))
    }) {
        let Some(binary) = bundle_executable(ipa, info_path) else {
            continue;
        };

        let folder = info_path.trim_end_matches("Info.plist").to_owned();

        if is_top_extension(&app, &folder)
            && ipa
                .read(&binary)
                .is_ok_and(|data| macho::is_encrypted(&data))
        {
            println!("removed encrypted extension {folder}");
            dropped.push(folder);
        } else {
            binaries.insert(binary);
        }
    }

    binaries.extend(
        names
            .into_iter()
            .filter(|name| name.starts_with(&app) && name.ends_with(".dylib")),
    );
    binaries.retain(|binary| !is_dropped(&dropped, binary));

    Ok(Layout {
        app,
        info,
        main,
        binaries,
        dropped,
    })
}

fn is_dropped(dropped: &[String], name: &str) -> bool {
    dropped.iter().any(|prefix| {
        name == prefix.trim_end_matches('/')
            || name.starts_with(&format!("{}/", prefix.trim_end_matches('/')))
    })
}

pub const SPEECH_USAGE: &str = "astral plugins transcribe audio on this device when you allow it.";

fn any_file_document_type() -> Value {
    let mut kind = Dictionary::new();
    kind.insert("CFBundleTypeName".into(), Value::String("File".into()));
    kind.insert("LSHandlerRank".into(), Value::String("Alternate".into()));
    kind.insert(
        "LSItemContentTypes".into(),
        Value::Array(vec![
            Value::String("public.item".into()),
            Value::String("public.content".into()),
        ]),
    );

    Value::Array(vec![Value::Dictionary(kind)])
}

const SIDELOADER_SCHEMES: [&str; 4] = ["altstore-classic", "sidestore", "feather", "ryuksign"];

fn query_sideloader_schemes(info: &mut Dictionary) {
    let mut schemes = match info.remove("LSApplicationQueriesSchemes") {
        Some(Value::Array(schemes)) => schemes,
        _ => Vec::new(),
    };

    for scheme in SIDELOADER_SCHEMES {
        if !schemes
            .iter()
            .any(|known| known.as_string() == Some(scheme))
        {
            schemes.push(Value::String(scheme.into()));
        }
    }

    info.insert("LSApplicationQueriesSchemes".into(), Value::Array(schemes));
}

pub fn tweak_info(info: &mut Dictionary) {
    query_sideloader_schemes(info);
    info.remove("UISupportedDevices");
    info.insert("UISupportsDocumentBrowser".into(), Value::Boolean(true));
    info.insert("UIFileSharingEnabled".into(), Value::Boolean(true));
    if !info.contains_key("CFBundleDocumentTypes") {
        info.insert("CFBundleDocumentTypes".into(), any_file_document_type());
    }
    if !info.contains_key("NSSpeechRecognitionUsageDescription") {
        info.insert(
            "NSSpeechRecognitionUsageDescription".into(),
            Value::String(SPEECH_USAGE.into()),
        );
    }
}

fn patch_info(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut info = archive::read_plist(data)?;
    tweak_info(&mut info);

    archive::write_plist(info, archive::is_binary_plist(data))
}

pub fn wire_main(data: &[u8], dylibs: &[String]) -> Result<Vec<u8>, String> {
    let mut patched = macho::add_rpath(&macho::thin_arm64(data), FRAMEWORKS_RPATH)?;

    for dylib in dylibs {
        patched = macho::add_weak_dylib(&patched, &format!("@rpath/{dylib}"))?;
    }

    Ok(patched)
}

fn deb_dylibs(deb: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let dylibs: Vec<(String, Vec<u8>)> = deb_reader::data_files(deb)?
        .into_iter()
        .filter(|file| file.path.ends_with(".dylib"))
        .filter_map(|file| {
            let name = file.path.rsplit('/').next()?.to_owned();
            Some((name, file.data))
        })
        .collect();

    if dylibs.is_empty() {
        return Err("the package carries no dylib to inject".into());
    }

    Ok(dylibs)
}

fn bundle_additions(app: &str, bundle: &Path) -> Result<Vec<Addition>, String> {
    Ok(deb_writer::tree(bundle)?
        .into_iter()
        .filter(|entry| !entry.path.split('/').any(|part| part.starts_with('.')))
        .filter_map(|entry| {
            Some(Addition {
                name: format!("{app}{BUNDLE_FOLDER}/{}", entry.path),
                mode: FILE_MODE,
                data: entry.contents?,
            })
        })
        .collect())
}

pub fn inject(ipa_path: &Path, deb: &[u8], bundle: &Path, sign: Signer) -> Result<(), String> {
    let dylibs = deb_dylibs(deb)?;
    let names: Vec<String> = dylibs.iter().map(|(name, _)| name.clone()).collect();
    let mut ipa = Ipa::open(ipa_path)?;
    let layout = layout(&mut ipa, &names)?;
    let entitlements = macho::entitlement_dictionary(&ipa.read(&layout.main)?);
    drop(ipa);
    let mut additions = Vec::new();

    for (name, data) in &dylibs {
        additions.push(Addition {
            name: format!("{}Frameworks/{name}", layout.app),
            mode: EXECUTABLE_MODE,
            data: sign(&macho::thin_arm64(data), None)?,
        });
    }

    additions.extend(bundle_additions(&layout.app, bundle)?);

    archive::rewrite(
        ipa_path,
        "inject",
        |name| {
            if is_hidden(&layout.app, name) || is_dropped(&layout.dropped, name) {
                return Action::Drop;
            }

            if name == layout.info {
                return Action::Patch(Box::new(|data| patch_info(&data)));
            }

            if name == layout.main {
                let names = names.clone();
                let entitlements = entitlements.clone();
                return Action::Patch(Box::new(move |data| {
                    sign(&wire_main(&data, &names)?, entitlements.as_ref())
                }));
            }

            if layout.binaries.contains(name) {
                return Action::Patch(Box::new(move |data| sign(&macho::thin_arm64(&data), None)));
            }

            Action::Keep
        },
        additions,
    )
}
