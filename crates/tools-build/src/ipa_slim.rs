use std::collections::BTreeSet;
use std::path::Path;

use plist::Value;

use crate::ipa_archive::{self as archive, Action, Ipa};
use crate::macho;

const REACT_NATIVE_FILES: [&str; 2] = ["main.jsbundle", "metro_deflated_assets.pack"];
const UNUSED_FONTS: [&str; 8] = [
    "sourcecodepro-400-normal.ttf",
    "sourcecodepro-700-bold.ttf",
    "ggmono-400-normal.ttf",
    "ggmono-600-semibold.ttf",
    "ggmono-700-bold.ttf",
    "abcgintodiscordnord-700-bolditalic.ttf",
    "abcgintodiscordnord-900-blackitalic.ttf",
    "abcgintonord-800-extrabolditalic.ttf",
];
const PHOENIX: &str = "Frameworks/PhoenixFatClient.framework/";
const SHARED_IMAGES: &str = "rn_shared_images.txt";
const PHOENIX_BINARY: &str = "PhoenixFatClient";
const ASSETS: &str = "assets/";
const HERMES: &str = "Frameworks/hermesvm.framework/";
const HERMES_LOAD: &str = "@rpath/hermesvm.framework/hermesvm";
const APP_FONTS: &str = "UIAppFonts";

pub struct Slimmed {
    pub dropped: usize,
    pub bytes: u64,
}

fn shared_image_files(list: &str) -> BTreeSet<String> {
    let mut files = BTreeSet::new();

    for line in list.lines() {
        let columns: Vec<&str> = line.split('\t').collect();
        let [_, path, scales, ..] = columns.as_slice() else {
            continue;
        };

        files.insert((*path).to_owned());

        for scale in scales.split(',').map(str::trim) {
            files.insert(format!("{path}@{scale}x"));
        }
    }

    files
}

fn asset_stem(file: &str) -> &str {
    let base = file.rsplit_once('.').map_or(file, |(base, _)| base);

    match base.rsplit_once('@') {
        Some((stem, scale)) if scale.ends_with('x') => stem,
        _ => base,
    }
}

fn named_in(binaries: &[Vec<u8>], name: &str) -> bool {
    binaries
        .iter()
        .any(|binary| memchr::memmem::find(binary, name.as_bytes()).is_some())
}

pub fn unused_assets(ipa: &mut Ipa, app: &str) -> Result<BTreeSet<String>, String> {
    let listed =
        String::from_utf8_lossy(&ipa.read(&format!("{app}{PHOENIX}{SHARED_IMAGES}"))?).into_owned();
    let shared = shared_image_files(&listed);
    let executable = archive::text(&ipa.info(app)?, "CFBundleExecutable");
    let binaries = [
        ipa.read(&format!("{app}{PHOENIX}{PHOENIX_BINARY}"))?,
        ipa.read(&format!("{app}{executable}"))?,
    ];
    let prefix = format!("{app}{ASSETS}");

    Ok(ipa
        .ordered_names()?
        .into_iter()
        .filter(|name| name.starts_with(&prefix) && !name.ends_with('/'))
        .filter(|name| {
            let relative = &name[app.len()..];
            let file = relative.rsplit('/').next().unwrap_or(relative);
            let without_extension = relative.rsplit_once('.').map_or(relative, |(base, _)| base);

            !shared.contains(without_extension) && !named_in(&binaries, asset_stem(file))
        })
        .collect())
}

fn without_unused_fonts(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut info = archive::read_plist(data)?;

    if let Some(Value::Array(fonts)) = info.get_mut(APP_FONTS) {
        fonts.retain(|font| {
            font.as_string()
                .is_none_or(|font| !UNUSED_FONTS.contains(&font))
        });
    }

    archive::write_plist(info, archive::is_binary_plist(data))
}

pub fn slim(ipa_path: &Path) -> Result<Slimmed, String> {
    let mut ipa = Ipa::open(ipa_path)?;
    let app = ipa.app()?;
    let mut dropped = unused_assets(&mut ipa, &app)?;
    dropped.extend(
        REACT_NATIVE_FILES
            .iter()
            .chain(UNUSED_FONTS.iter())
            .map(|file| format!("{app}{file}"))
            .filter(|name| ipa.has(name)),
    );
    let hermes = format!("{app}{HERMES}");
    let executable = archive::text(&ipa.info(&app)?, "CFBundleExecutable");
    let main = format!("{app}{executable}");
    let weakens_hermes = macho::loads_dylib(&macho::thin_arm64(&ipa.read(&main)?), HERMES_LOAD);

    if weakens_hermes {
        dropped.extend(
            ipa.ordered_names()?
                .into_iter()
                .filter(|name| name.starts_with(&hermes) && !name.ends_with('/')),
        );
    }

    let info = format!("{app}Info.plist");
    let bytes = dropped.iter().map(|name| ipa.size(name)).sum();
    let count = dropped.len();
    drop(ipa);

    archive::rewrite(
        ipa_path,
        "slim",
        |name| {
            if dropped.contains(name) || name.starts_with(&hermes) && weakens_hermes {
                Action::Drop
            } else if name == main && weakens_hermes {
                Action::Patch(Box::new(|data| {
                    macho::weaken_dylib(&macho::thin_arm64(&data), HERMES_LOAD)
                }))
            } else if name == info {
                Action::Patch(Box::new(|data| without_unused_fonts(&data)))
            } else {
                Action::Keep
            }
        },
        Vec::new(),
    )?;

    Ok(Slimmed {
        dropped: count,
        bytes,
    })
}
