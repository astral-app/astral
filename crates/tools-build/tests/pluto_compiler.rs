use std::path::{Path, PathBuf};

use astral_core::lua::{fn_keyword, platform_constants};
use astral_tools_build::platform_folding;

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn lua_files(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            lua_files(&path, found);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "lua" || extension == "pluto")
        {
            found.push(path);
        }
    }
}

fn variants(source: &[u8]) -> Vec<Vec<u8>> {
    if !platform_constants::uses_constants(source) {
        return vec![source.to_vec()];
    }
    platform_constants::PLATFORMS
        .iter()
        .map(|platform| {
            let folded = platform_folding::fold(source, platform);
            platform_constants::with_defines(&folded, platform)
        })
        .collect()
}

const CORPUS: &str = "crates/pluto/tests/corpus";
const RECORDED: &str = "crates/pluto/tests/corpus.expected";

struct Case {
    name: String,
    source: Vec<u8>,
}

fn hash(bytes: &[u8]) -> String {
    use sha2::Digest;

    sha2::Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn basic_suite(source: &str) -> String {
    rename_identifier(source, "fn", "fnx")
        .lines()
        .map(|line| if line.contains("$url.") { "" } else { line })
        .collect::<Vec<_>>()
        .join("\n")
        .replace(
            "    assert(t.scheme == \"https\")\n    assert(t.host == \"google.com\")",
            "",
        )
}

fn cases() -> Vec<Case> {
    let root = workspace_root().join(CORPUS);
    let mut files = Vec::new();
    lua_files(&root, &mut files);
    files.sort();
    let mut cases = Vec::new();

    for path in files {
        let name = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();
        let source = std::fs::read(&path).expect("corpus file");

        if name == "pluto/basic.pluto" {
            let text = String::from_utf8_lossy(&source);
            cases.push(Case {
                name: "pluto/basic.pluto without fn".to_owned(),
                source: basic_suite(&text).into_bytes(),
            });
        }

        for (index, source) in variants(&source).into_iter().enumerate() {
            cases.push(Case {
                name: format!("{name} {index}"),
                source,
            });
        }
    }

    cases
}

fn rename_identifier(source: &str, from: &str, to: &str) -> String {
    let is_identifier = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let bytes = source.as_bytes();
    let mut renamed = String::with_capacity(source.len());
    let mut at = 0;
    while at < bytes.len() {
        let starts_word = at == 0 || !is_identifier(bytes[at - 1]);
        let end = at + from.len();
        let ends_word = end >= bytes.len() || !is_identifier(bytes[end]);
        if starts_word && ends_word && source[at..].starts_with(from) {
            renamed.push_str(to);
            at = end;
        } else {
            let character = source[at..].chars().next().expect("character");
            renamed.push(character);
            at += character.len_utf8();
        }
    }
    renamed
}

#[test]
fn bytecode_matches_what_c_pluto_wrote() {
    let recorded = std::fs::read_to_string(workspace_root().join(RECORDED)).expect("recording");
    let recorded: std::collections::BTreeMap<&str, &str> = recorded
        .lines()
        .filter_map(|line| line.split_once(" = "))
        .collect();
    let mut compared = 0;
    let mut mismatched = Vec::new();

    for case in cases() {
        let Some(expected) = recorded.get(case.name.as_str()) else {
            continue;
        };
        compared += 1;

        match astral_pluto::compile(&fn_keyword::desugar(&case.source), "=corpus") {
            Ok(actual) if hash(&actual) == *expected => {
                if let Err(error) = astral_pluto::verify(&actual) {
                    mismatched.push(format!("{}: verifier rejected it: {error}", case.name));
                }
            }
            Ok(actual) => mismatched.push(format!(
                "{}: different bytecode, now {}",
                case.name,
                hash(&actual)
            )),
            Err(error) => mismatched.push(format!("{}: {error}", case.name)),
        }
    }

    assert_eq!(compared, recorded.len(), "a recorded file is missing");
    assert!(mismatched.is_empty(), "{}", mismatched.join("\n"));
}
