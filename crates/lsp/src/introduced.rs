use std::sync::LazyLock;

use regex::Regex;

const INTRODUCED: &str = include_str!("../../../packages/sdk/introduced.toml");

static NAME: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\bastral(?:\.[A-Za-z_]+)+").ok());

type Version = [u32; 3];

fn parsed(version: &str) -> Version {
    let mut parts = version.split('.').map(|part| part.parse().unwrap_or(0));

    std::array::from_fn(|_| parts.next().unwrap_or(0))
}

pub fn versions() -> Vec<&'static str> {
    INTRODUCED
        .lines()
        .filter_map(|line| line.strip_prefix('"')?.split_once("\" = "))
        .map(|(version, _)| version)
        .collect()
}

fn introduced(path: &str) -> Option<&'static str> {
    let quoted = format!("\"{path}\"");
    let at = INTRODUCED.find(&quoted)?;

    INTRODUCED[..at]
        .rmatch_indices("\" = [")
        .next()
        .and_then(|(end, _)| INTRODUCED[..end].rsplit('"').next())
}

pub fn needed(source: &str) -> &'static str {
    let oldest = "0.0.0";
    let Some(name) = NAME.as_ref() else {
        return oldest;
    };
    let code = astral_lint::mask::code_mask(source);

    name.find_iter(&code)
        .filter_map(|found| introduced(found.as_str()))
        .chain(astral_lint::language::newest_syntax(source).map(|(version, _)| version))
        .max_by_key(|version| parsed(version))
        .unwrap_or(oldest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_call_decides_what_an_addon_needs() {
        assert_eq!(needed("print(astral.id)"), "0.0.0");
        assert_eq!(
            needed("astral.haptics.pattern({}) astral.crypto.uuid()"),
            "0.3.0"
        );
        assert_eq!(needed("local v = try f()"), "0.14.0");
    }

    #[test]
    fn versions_are_listed_newest_first() {
        let listed = versions();
        assert!(listed.is_sorted_by(|newer, older| parsed(newer) > parsed(older)));
        assert!(listed.contains(&"0.2.0"));
    }
}
