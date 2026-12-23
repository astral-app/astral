use std::collections::BTreeSet;
use std::path::Path;

use crate::files;
use crate::repo;

const FIELD: &str = r#"\bstring = "([A-Z][A-Z0-9_]*)""#;
const TESTS: &str = "tests";

pub fn used_in(source: &str) -> BTreeSet<String> {
    let field = regex::Regex::new(FIELD).expect("valid pattern");

    field
        .captures_iter(source)
        .map(|found| found[1].to_owned())
        .collect()
}

pub fn used_by_addons() -> Result<BTreeSet<String>, String> {
    let mut used = BTreeSet::new();
    let mut failure = None;

    for folder in repo::all_plugin_folders()? {
        files::walk(&folder, &|path: &Path| path.ends_with(TESTS), &mut |path| {
            if path.extension().is_none_or(|extension| extension != "lua") {
                return;
            }

            match repo::read(path) {
                Ok(source) => used.extend(used_in(&source)),
                Err(error) => failure = Some(error),
            }
        });
    }

    failure.map_or(Ok(used), Err)
}
