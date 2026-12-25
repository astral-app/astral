use std::path::Path;

use crate::arsc::{self, Kind};
use crate::axml;
use crate::axml_writer::{Element, Value, android, element, write};
use crate::ipa_archive::{self as archive, Action, Addition, Ipa};

const MANIFEST: &str = "AndroidManifest.xml";
const RESOURCES: &str = "resources.arsc";
const PACKAGE: &str = "app.astral.icons";
const FOLDER: &str = "res/astral";
const FILE_MODE: u32 = 0o644;
const ANY_DENSITY: u16 = 0xfffe;
const PICTURE_DENSITY: u16 = 640;
const ICON_KIND: usize = 0;
const PICTURE_KIND: usize = 1;
const MONOCHROME: &str = "astral-monochrome";

pub const PICTURES: [&str; 5] = [
    "astral-background",
    "astral-foreground",
    MONOCHROME,
    "midnight-background",
    "midnight-foreground",
];

struct Icon {
    alias: &'static str,
    resource: &'static str,
    background: &'static str,
    foreground: &'static str,
}

const ICONS: [Icon; 2] = [
    Icon {
        alias: "app.astral.icon.AstralIcon",
        resource: "astral",
        background: "astral-background",
        foreground: "astral-foreground",
    },
    Icon {
        alias: "app.astral.icon.AstralMidnightIcon",
        resource: "midnight",
        background: "midnight-background",
        foreground: "midnight-foreground",
    },
];

fn picture_id(name: &str) -> u32 {
    let entry = PICTURES
        .iter()
        .position(|picture| *picture == name)
        .unwrap_or_default();

    arsc::resource_id(PICTURE_KIND, entry)
}

fn layer(name: &str, picture: &str) -> Element {
    element(
        name,
        vec![android("drawable", Value::Reference(picture_id(picture)))],
        Vec::new(),
    )
}

fn adaptive_icon(icon: &Icon) -> Result<Vec<u8>, String> {
    write(&element(
        "adaptive-icon",
        Vec::new(),
        vec![
            layer("background", icon.background),
            layer("foreground", icon.foreground),
            layer("monochrome", MONOCHROME),
        ],
    ))
}

fn icon_file(icon: &Icon) -> String {
    format!("{FOLDER}/{}.xml", icon.resource)
}

fn picture_file(picture: &str) -> String {
    format!("{FOLDER}/{picture}.png")
}

fn with_icons(table: &[u8]) -> Result<Vec<u8>, String> {
    arsc::add_package(
        table,
        PACKAGE,
        &[
            Kind {
                name: "mipmap",
                density: ANY_DENSITY,
                files: ICONS
                    .iter()
                    .map(|icon| (icon.resource, icon_file(icon)))
                    .collect(),
            },
            Kind {
                name: "drawable",
                density: PICTURE_DENSITY,
                files: PICTURES
                    .iter()
                    .map(|picture| (*picture, picture_file(picture)))
                    .collect(),
            },
        ],
    )
}

fn additions(pictures: &Path) -> Result<Vec<Addition>, String> {
    let mut added = Vec::new();

    for icon in &ICONS {
        added.push(Addition {
            name: icon_file(icon),
            mode: FILE_MODE,
            data: adaptive_icon(icon)?,
        });
    }

    for picture in PICTURES {
        let path = pictures.join(format!("{picture}.png"));
        added.push(Addition {
            name: picture_file(picture),
            mode: FILE_MODE,
            data: std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?,
        });
    }

    Ok(added)
}

pub struct Patched {
    pub manifest: Vec<u8>,
    pub table: Vec<u8>,
}

pub fn patched(manifest: &[u8], table: &[u8]) -> Result<Option<Patched>, String> {
    let aliases: Vec<(&str, u32)> = ICONS
        .iter()
        .enumerate()
        .map(|(index, icon)| (icon.alias, arsc::resource_id(ICON_KIND, index)))
        .collect();

    let Some(manifest) = axml::add_launcher_aliases(manifest, &aliases)? else {
        return Ok(None);
    };

    Ok(Some(Patched {
        manifest,
        table: with_icons(table)?,
    }))
}

pub fn add(apk: &Path, pictures: &Path) -> Result<bool, String> {
    let mut opened = Ipa::open(apk)?;
    let found = patched(&opened.read(MANIFEST)?, &opened.read(RESOURCES)?)?;
    drop(opened);

    let Some(Patched { manifest, table }) = found else {
        return Ok(false);
    };

    archive::rewrite(
        apk,
        "launcher-icons",
        |name| {
            let replaced = match name {
                MANIFEST => manifest.clone(),
                RESOURCES => table.clone(),
                _ if name.starts_with(FOLDER) => return Action::Drop,
                _ => return Action::Keep,
            };

            Action::Patch(Box::new(move |_| Ok(replaced)))
        },
        additions(pictures)?,
    )?;

    Ok(true)
}
