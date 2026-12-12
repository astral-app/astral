use std::path::Path;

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
const LIBRARIES: &str = "lib/";

fn unused_library(name: &str) -> bool {
    name.strip_prefix(LIBRARIES)
        .and_then(|path| path.rsplit_once('/'))
        .is_some_and(|(_, file)| UNUSED_LIBRARIES.contains(&file))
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
    let bytes = dropped
        .iter()
        .chain(&emptied)
        .map(|name| archive.size(name))
        .sum();
    let count = dropped.len() + emptied.len();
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
