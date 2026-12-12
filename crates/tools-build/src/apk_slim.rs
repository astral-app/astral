use std::path::Path;

use crate::empty_library::empty_library;
use crate::ipa_archive::{self as archive, Action, Ipa};
use crate::ipa_slim::Slimmed;

const REACT_NATIVE_BUNDLES: [&str; 2] = [
    "assets/index.android.bundle",
    "assets/index.android.bundle.patch",
];
const UNUSED_LIBRARIES: [&str; 6] = [
    "libreanimated.so",
    "libworklets.so",
    "libgesturehandler.so",
    "librnscreens.so",
    "libreact_utilities.so",
    "libtimezone-hermes-fix.so",
];
const CODEGEN_PREFIX: &str = "libreact_codegen_";
const HOLLOWED_LIBRARIES: [&str; 3] = ["libhermesvm.so", "libhermestooling.so", "libappmodules.so"];
const LIBRARIES: &str = "lib/";

fn library_file(name: &str) -> Option<&str> {
    let (_, file) = name.strip_prefix(LIBRARIES)?.rsplit_once('/')?;
    Some(file)
}

fn unused_library(name: &str) -> bool {
    library_file(name)
        .is_some_and(|file| UNUSED_LIBRARIES.contains(&file) || file.starts_with(CODEGEN_PREFIX))
}

fn hollowed_library(name: &str) -> bool {
    library_file(name).is_some_and(|file| HOLLOWED_LIBRARIES.contains(&file))
}

pub fn slim(apk: &Path) -> Result<Slimmed, String> {
    let mut archive = Ipa::open(apk)?;
    let names = archive.ordered_names()?;
    let dropped: Vec<String> = names
        .iter()
        .filter(|name| unused_library(name))
        .cloned()
        .collect();
    let emptied: Vec<String> = names
        .iter()
        .filter(|name| REACT_NATIVE_BUNDLES.contains(&name.as_str()))
        .cloned()
        .collect();
    let hollowed: Vec<String> = names
        .iter()
        .filter(|name| hollowed_library(name))
        .cloned()
        .collect();
    let bytes = dropped
        .iter()
        .chain(&emptied)
        .chain(&hollowed)
        .map(|name| archive.size(name))
        .sum();
    let count = dropped.len() + emptied.len() + hollowed.len();
    drop(archive);

    if count == 0 {
        return Ok(Slimmed {
            dropped: 0,
            bytes: 0,
        });
    }

    archive::rewrite(
        apk,
        "slim",
        |name| {
            if dropped.iter().any(|entry| entry == name) {
                Action::Drop
            } else if emptied.iter().any(|entry| entry == name) {
                Action::Patch(Box::new(|_| Ok(Vec::new())))
            } else if hollowed_library(name) {
                Action::Patch(Box::new(|_| Ok(empty_library())))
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
