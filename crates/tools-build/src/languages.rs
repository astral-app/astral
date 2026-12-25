use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::dictionary::digest;
use crate::{files, repo};

pub const FOLDER: &str = "languages";
const SECTION: &str = "[astral.languages]";
const TEXT_FIELDS: [&str; 2] = ["name", "description"];

fn files_in(root: &Path) -> Vec<PathBuf> {
    let mut found = files::glob(&root.join(FOLDER).join("*.toml"));
    found.sort();
    found
}

fn locale_of(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Writes the digest of every language file into the index, so signing the index signs them too.
pub fn with_digests(index: &str, digests: &BTreeMap<String, String>) -> String {
    let mut lines: Vec<&str> = Vec::new();
    let mut in_section = false;

    for line in index.lines() {
        if line.trim_start().starts_with('[') {
            in_section = line.trim() == SECTION;
        }

        if !in_section {
            lines.push(line);
        }
    }

    let mut text = lines.join("\n") + "\n";

    if digests.is_empty() {
        return text;
    }

    if !text.contains("[astral]") {
        text = format!("[astral]\n\n{text}");
    }

    let start = text.find("[astral]").unwrap_or_default();
    let end = text[start + 1..]
        .find("\n[")
        .map_or(text.len(), |next| start + next + 2);
    let entries: String = digests
        .iter()
        .map(|(locale, digest)| format!("{locale} = \"{digest}\"\n"))
        .collect();
    text.insert_str(end, &format!("{SECTION}\n{entries}\n"));

    text
}

pub fn record(root: &Path) -> Result<(), String> {
    let index_path = root.join("index.toml");
    let index = repo::read(&index_path)?;
    let mut digests = BTreeMap::new();

    for path in files_in(root) {
        let contents =
            std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        digests.insert(locale_of(&path), digest(&contents));
    }

    if digests.is_empty() && !index.contains(SECTION) {
        return Ok(());
    }

    std::fs::write(&index_path, with_digests(&index, &digests))
        .map_err(|error| format!("{}: {error}", index_path.display()))
}

fn listed(index: &str) -> Result<BTreeSet<String>, String> {
    let index: toml::Table = toml::from_str(index).map_err(|error| error.to_string())?;

    Ok(index
        .values()
        .filter_map(toml::Value::as_array)
        .flatten()
        .filter_map(|entry| entry.get("id")?.as_str().map(str::to_owned))
        .collect())
}

/// What is wrong with one language file: an addon the catalog lacks, or a field that is no text.
pub fn problems(text: &str, listed: &BTreeSet<String>) -> Vec<String> {
    let table: toml::Table = match toml::from_str(text) {
        Ok(table) => table,
        Err(error) => return vec![error.to_string()],
    };

    let mut problems = Vec::new();

    for (id, entry) in &table {
        if !listed.contains(id) {
            problems.push(format!("{id} is not in the catalog"));
        }

        let Some(fields) = entry.as_table() else {
            problems.push(format!("{id} is not a section"));
            continue;
        };

        for (field, value) in fields {
            if !TEXT_FIELDS.contains(&field.as_str()) {
                problems.push(format!("{id} has the unknown field {field}"));
            } else if value.as_str().is_none_or(|text| text.trim().is_empty()) {
                problems.push(format!("{id} has no {field}"));
            }
        }
    }

    problems
}

pub fn check(root: &Path) -> Result<Vec<String>, String> {
    let listed = listed(&repo::read(&root.join("index.toml"))?)?;
    let mut found = Vec::new();

    for path in files_in(root) {
        found.extend(
            problems(&repo::read(&path)?, &listed)
                .into_iter()
                .map(|problem| format!("{FOLDER}/{}.toml: {problem}", locale_of(&path))),
        );
    }

    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = "[astral]\nversion = \"0.65.0\"\nsequence = 3\n\n[compatibility]\npassive = []\n\n[[plugins]]\nid = \"a.b\"\n";

    fn digests(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(locale, digest)| ((*locale).to_owned(), (*digest).to_owned()))
            .collect()
    }

    #[test]
    fn digests_replace_the_older_ones_and_leave_the_rest_alone() {
        let once = with_digests(INDEX, &digests(&[("de", "aa"), ("fr", "bb")]));
        let twice = with_digests(&once, &digests(&[("de", "cc")]));

        assert_eq!(
            once,
            INDEX.replace(
                "[compatibility]",
                "[astral.languages]\nde = \"aa\"\nfr = \"bb\"\n\n[compatibility]"
            )
        );
        assert_eq!(
            twice,
            INDEX.replace(
                "[compatibility]",
                "[astral.languages]\nde = \"cc\"\n\n[compatibility]"
            )
        );
        assert_eq!(with_digests(&twice, &BTreeMap::new()), INDEX);
    }

    #[test]
    fn a_catalog_without_an_astral_section_gets_one() {
        let index = "[[plugins]]\nid = \"a.b\"\n";
        let parsed: toml::Table =
            toml::from_str(&with_digests(index, &digests(&[("pt-BR", "aa")]))).unwrap();

        assert_eq!(parsed["astral"]["languages"]["pt-BR"].as_str(), Some("aa"));
        assert_eq!(parsed["plugins"][0]["id"].as_str(), Some("a.b"));
    }

    #[test]
    fn the_sequence_stays_in_the_astral_section() {
        let stamped = with_digests(INDEX, &digests(&[("de", "aa")]));

        assert_eq!(crate::transparency::with_sequence(&stamped, 3), stamped);
    }

    #[test]
    fn a_language_file_may_only_name_listed_addons_and_texts() {
        let listed = BTreeSet::from(["a.b".to_owned()]);

        assert!(problems("[\"a.b\"]\nname = \"Eins\"\n", &listed).is_empty());
        assert_eq!(
            problems(
                "[\"a.b\"]\nname = \"\"\nicon = \"x\"\n\n[\"c.d\"]\ndescription = \"Zwei\"\n",
                &listed
            ),
            [
                "a.b has no name",
                "a.b has the unknown field icon",
                "c.d is not in the catalog"
            ]
        );
    }
}
