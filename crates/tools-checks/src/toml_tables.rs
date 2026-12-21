use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, Value};

use astral_tools_build::repo;

const SKIPPED: [&str; 2] = ["vendor/", "node_modules/"];
const HAKARI_FILE: &str = "crates/workspace-hack/Cargo.toml";
const HAKARI_KEY: &str = "workspace-hack";

pub fn tracked_files() -> Result<Vec<String>, String> {
    Ok(repo::tracked_files(&["*.toml"])?
        .into_iter()
        .filter(|file| file != HAKARI_FILE)
        .filter(|file| {
            !SKIPPED
                .iter()
                .any(|prefix| file.starts_with(prefix) || file.contains(&format!("/{prefix}")))
        })
        .collect())
}

fn all_inline_tables(array: &toml_edit::Array) -> bool {
    !array.is_empty() && array.iter().all(Value::is_inline_table)
}

fn expand_table(table: &mut Table) {
    let keys: Vec<String> = table.iter().map(|(key, _)| key.to_owned()).collect();

    for key in keys.into_iter().filter(|key| key != HAKARI_KEY) {
        let Some(item) = table.get_mut(&key) else {
            continue;
        };

        let expanded = match item {
            Item::Value(Value::InlineTable(inline)) => {
                let mut nested = std::mem::take(inline).into_table();
                nested.set_implicit(false);
                Some(Item::Table(nested))
            }
            Item::Value(Value::Array(array)) if all_inline_tables(array) => {
                let mut tables = ArrayOfTables::new();

                for value in std::mem::take(array) {
                    if let Value::InlineTable(inline) = value {
                        tables.push(inline.into_table());
                    }
                }

                Some(Item::ArrayOfTables(tables))
            }
            _ => None,
        };

        if let Some(expanded) = expanded {
            *item = expanded;

            if let Some(mut name) = table.key_mut(&key) {
                name.leaf_decor_mut().clear();
                name.dotted_decor_mut().clear();
            }
        }

        match table.get_mut(&key) {
            Some(Item::Table(nested)) => expand_table(nested),
            Some(Item::ArrayOfTables(tables)) => tables.iter_mut().for_each(expand_table),
            _ => {}
        }
    }
}

fn renumber(table: &mut Table, next: &mut isize) {
    table.set_position(Some(*next));
    *next += 1;

    for (_, item) in table.iter_mut() {
        match item {
            Item::Table(nested) => renumber(nested, next),
            Item::ArrayOfTables(tables) => {
                tables.iter_mut().for_each(|nested| renumber(nested, next))
            }
            _ => {}
        }
    }
}

pub fn expanded(text: &str) -> Result<String, String> {
    let mut document: DocumentMut = text
        .parse()
        .map_err(|error: toml_edit::TomlError| error.to_string())?;
    expand_table(document.as_table_mut());
    let mut next = 0;
    renumber(document.as_table_mut(), &mut next);

    Ok(document.to_string())
}

fn inline_paths(table: &Table, path: &str, found: &mut Vec<String>) {
    for (key, item) in table.iter().filter(|(key, _)| *key != HAKARI_KEY) {
        let here = if path.is_empty() {
            key.to_owned()
        } else {
            format!("{path}.{key}")
        };

        match item {
            Item::Value(Value::InlineTable(_)) => found.push(here),
            Item::Value(Value::Array(array)) if array.iter().any(Value::is_inline_table) => {
                found.push(here);
            }
            Item::Table(nested) => inline_paths(nested, &here, found),
            Item::ArrayOfTables(tables) => tables
                .iter()
                .for_each(|nested| inline_paths(nested, &here, found)),
            _ => {}
        }
    }
}

pub fn problems(file: &str, text: &str) -> Vec<String> {
    let document: DocumentMut = match text.parse() {
        Ok(document) => document,
        Err(error) => return vec![format!("{file}: {error}")],
    };

    if file == HAKARI_FILE {
        return Vec::new();
    }

    let mut paths = Vec::new();
    inline_paths(document.as_table(), "", &mut paths);

    paths
        .into_iter()
        .map(|path| format!("{file}: `{path}` uses an inline table; write it as a [section] (astral format does this)"))
        .collect()
}

pub fn check(files: &[String]) -> Result<(), String> {
    let mut found = Vec::new();

    for file in files.iter().filter(|file| repo::exists(file)) {
        found.extend(problems(file, &repo::read(&repo::path(&[file]))?));
    }

    if found.is_empty() {
        Ok(())
    } else {
        Err(found.join("\n"))
    }
}

pub fn fix(files: &[String]) -> Result<(), String> {
    for file in files.iter().filter(|file| repo::exists(file)) {
        let text = repo::read(&repo::path(&[file]))?;

        if problems(file, &text).is_empty() {
            continue;
        }

        let formatted = expanded(&text).map_err(|error| format!("{file}: {error}"))?;
        std::fs::write(repo::path(&[file]), formatted)
            .map_err(|error| format!("{file}: {error}"))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_hakari_tables_keep_their_own_format() {
        assert!(problems(HAKARI_FILE, "dependency = { version = '1' }").is_empty());
        assert!(!problems(HAKARI_FILE, "dependency = {").is_empty());
    }

    #[test]
    fn inline_dependencies_become_sections_beside_their_parent() {
        let text = "[package]\nname = \"a\"\n\n[dependencies]\nserde = { version = \"1\", features = [\"derive\"] }\nlibc = \"0.2\"\n\n[lints.rust]\nunsafe_code = \"deny\"\n";
        let formatted = expanded(text).unwrap();

        assert_eq!(
            formatted,
            "[package]\nname = \"a\"\n\n[dependencies]\nlibc = \"0.2\"\n\n[dependencies.serde]\nversion = \"1\"\nfeatures = [\"derive\"]\n\n[lints.rust]\nunsafe_code = \"deny\"\n"
        );
        assert!(problems("Cargo.toml", &formatted).is_empty());
        assert_eq!(
            toml::from_str::<toml::Value>(text).unwrap(),
            toml::from_str::<toml::Value>(&formatted).unwrap()
        );
    }

    #[test]
    fn arrays_of_inline_tables_become_arrays_of_tables() {
        let text = "[[plugins]]\nid = \"a\"\nauthors = [{ name = \"adrian\", id = \"1\" }, { name = \"mario\", id = \"2\" }]\n\n[[plugins]]\nid = \"b\"\n";
        let formatted = expanded(text).unwrap();

        assert!(problems("index.toml", &formatted).is_empty());
        assert!(formatted.contains("[[plugins.authors]]\nname = \"adrian\""));
        assert_eq!(
            toml::from_str::<toml::Value>(text).unwrap(),
            toml::from_str::<toml::Value>(&formatted).unwrap()
        );
    }

    #[test]
    fn inline_tables_are_reported_by_path() {
        let found = problems(
            "a.toml",
            "[colors]\nlink = { dark = \"#fff\" }\nlist = [1, 2]\n",
        );

        assert_eq!(found.len(), 1);
        assert!(found[0].contains("`colors.link`"));
    }
}
