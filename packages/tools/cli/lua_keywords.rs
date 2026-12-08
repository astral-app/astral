use crate::repo;

pub use astral_lint::keywords::{KEYWORD, Word, fix, long_keywords};

pub fn check(files: &[String]) -> Result<(), String> {
    let mut problems = Vec::new();
    for file in files {
        let source = repo::read(&repo::path(&[file]))?;
        for word in long_keywords(&source) {
            problems.push(format!(
                "{file}:{}: write `fn`, not `function`; `astral format` rewrites it (AGENTS.md)",
                word.line
            ));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("lua keywords:\n{}", problems.join("\n")))
    }
}

pub fn fix_files(files: &[String]) -> Result<(), String> {
    for file in files {
        let path = repo::path(&[file]);
        let source = repo::read(&path)?;
        let fixed = fix(&source);
        if fixed != source {
            std::fs::write(&path, fixed).map_err(|error| format!("{file}: {error}"))?;
        }
    }
    Ok(())
}
