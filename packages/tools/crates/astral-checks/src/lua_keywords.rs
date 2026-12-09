use astral_tools_support::problems;

pub use astral_lint::keywords::{KEYWORD, Word, fix, long_keywords};

pub fn check(files: &[String]) -> Result<(), String> {
    problems::check_files("lua keywords", files, |source| {
        long_keywords(source)
            .into_iter()
            .map(|word| {
                (
                    word.line,
                    "write `fn`, not `function`; `astral format` rewrites it (AGENTS.md)"
                        .to_owned(),
                )
            })
            .collect()
    })
}

pub fn fix_files(files: &[String]) -> Result<(), String> {
    problems::rewrite_files(files, fix)
}
