use std::path::{Path, PathBuf};

use astral_lsp::analysis::{SymbolKind, analyse};
use astral_lsp::infer::infer;
use astral_lsp::workspace::{module_file, plugin_root};

/// The share of an addon's locals that the editor has to know the type of, in percent.
const LEAST_SHARE: usize = 72;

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
fn most_locals_of_the_addons_have_a_known_type() {
    let mut files = Vec::new();
    addon_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/addons"),
        &mut files,
    );
    let (mut locals, mut known) = (0, 0);

    for file in files {
        let source = std::fs::read_to_string(&file).unwrap();
        let root = plugin_root(&file);

        let read =
            |module: &str| std::fs::read_to_string(module_file(root.as_deref()?, module)).ok();

        let found = infer(&source, &read);

        for symbol in analyse(&source)
            .symbols
            .iter()
            .filter(|symbol| symbol.kind == SymbolKind::Local)
        {
            locals += 1;
            known += usize::from(
                found
                    .seen
                    .iter()
                    .any(|seen| seen.span == symbol.definition && seen.value.is_known()),
            );
        }
    }

    println!("{known} of {locals} locals have a known type");
    assert!(
        known * 100 >= locals * LEAST_SHARE,
        "only {known} of {locals} locals have a known type"
    );
}
