use astral_tools_build::problems;

pub use astral_lint::keywords::{KEYWORD, Word, fix, long_keywords};
use astral_lint::safe_navigation::{NIL_FALLBACK, SAFE_NAVIGATION, nil_fallbacks, rewrites};

fn findings(source: &str) -> Vec<(usize, String)> {
    let keywords = long_keywords(source).into_iter().map(|word| {
        (
            word.line,
            "write `fn`, not `function`; `astral format` rewrites it (AGENTS.md)".to_owned(),
        )
    });
    let navigation = rewrites(source)
        .into_iter()
        .map(|rewrite| (rewrite.line, SAFE_NAVIGATION.to_owned()));
    let fallbacks = nil_fallbacks(source)
        .into_iter()
        .map(|line| (line, NIL_FALLBACK.to_owned()));

    keywords.chain(navigation).chain(fallbacks).collect()
}

pub fn check(files: &[String]) -> Result<(), String> {
    problems::check_files("lua keywords", files, findings)
}

pub fn fix_files(files: &[String]) -> Result<(), String> {
    problems::rewrite_files(files, |source| {
        astral_lint::safe_navigation::fix(&fix(source))
    })
}
