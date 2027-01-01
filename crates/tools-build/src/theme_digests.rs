use std::collections::BTreeMap;
use std::path::Path;

use crate::dictionary::digest;
use crate::{files, repo};

const SECTION: &str = "[[themes]]";
const FIELD: &str = "sha256";

fn value_of<'a>(line: &'a str, field: &str) -> Option<&'a str> {
    let (name, value) = line.split_once('=')?;

    (name.trim() == field).then(|| value.trim().trim_matches('"'))
}

/// Writes the digest of every theme into its entry, so signing the index signs the themes too.
pub fn with_digests(index: &str, digests: &BTreeMap<String, String>) -> String {
    let mut text = String::with_capacity(index.len());
    let mut in_theme = false;

    for line in index.lines() {
        if line.trim_start().starts_with('[') {
            in_theme = line.trim() == SECTION;
        }

        if in_theme && value_of(line, FIELD).is_some() {
            continue;
        }

        text += line;
        text.push('\n');

        let found = value_of(line, "base")
            .filter(|_| in_theme)
            .and_then(|base| digests.get(base));

        if let Some(digest) = found {
            text += &format!("{FIELD} = \"{digest}\"\n");
        }
    }

    text
}

/// Reads the themes beside `themes` and records their digests in the index of `root`.
pub fn record(root: &Path, themes: &Path) -> Result<(), String> {
    let index_path = root.join("index.toml");
    let index = repo::read(&index_path)?;
    let mut digests = BTreeMap::new();

    for path in files::glob(&themes.join("*.toml")) {
        let contents =
            std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        digests.insert(format!("themes/{name}"), digest(&contents));
    }

    let written = with_digests(&index, &digests);

    if written == index {
        return Ok(());
    }

    std::fs::write(&index_path, written)
        .map_err(|error| format!("{}: {error}", index_path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = "[[themes]]\nid = \"mana\"\nbase = \"themes/mana.toml\"\nadded = 1\n\n[[bundles]]\nid = \"mana\"\nbase = \"themes/mana.toml\"\n";

    fn digests(digest: &str) -> BTreeMap<String, String> {
        BTreeMap::from([("themes/mana.toml".to_owned(), digest.to_owned())])
    }

    #[test]
    fn only_themes_get_a_digest_and_it_follows_the_file() {
        let first = with_digests(INDEX, &digests("aa"));

        assert_eq!(
            first,
            INDEX.replacen("toml\"\n", "toml\"\nsha256 = \"aa\"\n", 1)
        );
        assert_eq!(
            with_digests(&first, &digests("bb")),
            first.replace("aa", "bb")
        );
    }
}
