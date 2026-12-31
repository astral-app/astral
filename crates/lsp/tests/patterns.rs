use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use astral_lsp::infer::infer;
use astral_lsp::patterns::{described, pattern_at, shown};
use astral_lsp::workspace::{module_file, plugin_root};
use astral_pluto_vm::pattern::{examples, is_match};

const LEAST_SHARE: usize = 97;
const LONGEST: Duration = Duration::from_millis(20);

fn alone(_module: &str) -> Option<String> {
    None
}

fn addon_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();

        if path.is_dir() {
            addon_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "lua") {
            found.push(path);
        }
    }
}

#[test]
fn a_pattern_is_found_where_it_is_written_and_where_it_is_named() {
    let source = "local LINK = \"https?://%w+\"\nlocal function read(text)\n    return text:match(LINK)\nend\nreturn read";

    for place in ["https", "LINK)"] {
        let used = pattern_at(source, source.find(place).unwrap(), &alone).expect(place);
        assert_eq!(used.pattern, "https?://%w+");
    }

    assert!(pattern_at(source, source.find("read").unwrap(), &alone).is_none());
}

#[test]
fn a_plain_search_is_no_pattern() {
    let plain = "return function(text) return text:find(\"a.b\", 1, true) end";
    let search = "return function(text) return text:find(\"a.b\") end";
    assert!(pattern_at(plain, plain.find("a.b").unwrap(), &alone).is_none());
    assert!(pattern_at(search, search.find("a.b").unwrap(), &alone).is_some());
}

#[test]
fn a_loop_takes_the_anchor_for_a_character() {
    let source = "return function(text) for word in text:gmatch(\"^a\") do print(word) end end";
    let used = pattern_at(source, source.find("^a").unwrap(), &alone).unwrap();
    assert!(
        shown(&used).unwrap()["catches"]
            .as_array()
            .unwrap()
            .iter()
            .all(|text| text.as_str().unwrap().contains("^a"))
    );
}

#[test]
fn an_editor_that_only_shows_text_gets_a_list() {
    let source = "return string.match(\"\", \"^%d+$\")";
    let used = pattern_at(source, source.find("%d").unwrap(), &alone).unwrap();
    let text = described(&used).unwrap();
    assert!(
        text.contains("Catches") && text.contains("Just misses"),
        "{text}"
    );
}

#[test]
fn the_patterns_of_the_addons_get_examples() {
    let mut files = Vec::new();
    addon_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/addons"),
        &mut files,
    );
    let mut patterns = BTreeSet::new();

    for file in files {
        let source = std::fs::read_to_string(&file).unwrap();
        let root = plugin_root(&file);

        let read =
            |module: &str| std::fs::read_to_string(module_file(root.as_deref()?, module)).ok();

        patterns.extend(
            infer(&source, &read)
                .patterns
                .iter()
                .map(|used| used.searched()),
        );
    }

    let mut without = Vec::new();
    let mut slowest = Duration::ZERO;

    for pattern in &patterns {
        let begun = Instant::now();
        let found = examples(pattern).unwrap();
        let took = begun.elapsed();

        if found.catches.is_empty() {
            without.push(String::from_utf8_lossy(pattern).into_owned());
        }

        assert!(
            found
                .catches
                .iter()
                .all(|text| is_match(text.as_bytes(), pattern))
        );
        assert!(
            !found
                .misses
                .iter()
                .any(|text| is_match(text.as_bytes(), pattern))
        );
        slowest = slowest.max(took);
    }

    let caught = patterns.len() - without.len();
    println!(
        "{caught} of {} patterns, slowest {slowest:?}, without: {without:?}",
        patterns.len()
    );
    assert!(caught * 100 >= patterns.len() * LEAST_SHARE, "{without:?}");
    assert!(cfg!(debug_assertions) || slowest < LONGEST, "{slowest:?}");
}
