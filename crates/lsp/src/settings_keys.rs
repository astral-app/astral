use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use astral_lint::lint::{Fix, Problem, Severity};
use astral_lint::suggest;
use regex::Regex;

use crate::analysis::{Analysis, Argument, analyse};
use crate::workspace::{Files, SETTINGS};

const REGISTERS: [&str; 8] = [
    "switch", "choice", "number", "text", "color", "entities", "button", "notice",
];

const USES: [&str; 3] = ["get", "set", "on_change"];
pub const PREFIX: &str = "astral.settings.";

static SCHEMA_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?m)^\s*key\s*=\s*"([^"]+)""#).expect("schema key pattern"));

static ANNOTATED_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?m)^\s*--.*@setting\b.*?\bkey\s*=\s*"([^"]+)""#).expect("annotation pattern")
});

/// Whether `astral.settings.<name>` takes the key of a setting first.
pub fn uses_key(name: &str) -> bool {
    USES.contains(&name)
}

fn captured(pattern: &Regex, text: &str) -> Vec<String> {
    pattern
        .captures_iter(text)
        .map(|capture| capture[1].to_owned())
        .collect()
}

pub fn registers(path: &str, arguments: &[Argument]) -> bool {
    if let Some(name) = path.strip_prefix(PREFIX) {
        return REGISTERS.contains(&name);
    }

    arguments.len() > 1
        && path
            .rsplit_once(':')
            .is_some_and(|(_, method)| REGISTERS.contains(&method))
}

fn calls(analysis: &Analysis) -> impl Iterator<Item = (String, &[Argument])> {
    analysis
        .calls
        .iter()
        .map(|call| (analysis.call_target(call), call.arguments.as_slice()))
}

fn literal_uses(analysis: &Analysis) -> Vec<(String, String, crate::analysis::Span)> {
    calls(analysis)
        .filter_map(|(path, arguments)| {
            let name = path.strip_prefix(PREFIX)?;
            let (key, span) = arguments.first()?.string.clone()?;

            USES.contains(&name).then(|| (name.to_owned(), key, span))
        })
        .collect()
}

#[derive(Debug, Default)]
pub struct Keys {
    declared: BTreeSet<String>,
    stored: BTreeSet<String>,
    dynamic: bool,
}

impl Keys {
    pub fn collect<'a>(schema: &str, sources: impl IntoIterator<Item = &'a str>) -> Self {
        let mut keys = Self {
            declared: captured(&SCHEMA_KEY, schema).into_iter().collect(),
            ..Self::default()
        };

        let mut read = BTreeSet::new();
        let mut written = BTreeSet::new();

        for source in sources {
            keys.declared.extend(captured(&ANNOTATED_KEY, source));
            let analysis = analyse(source);

            for (path, arguments) in calls(&analysis) {
                if !registers(&path, arguments) {
                    continue;
                }

                match arguments.first().and_then(|first| first.string.as_ref()) {
                    Some((key, _)) => {
                        keys.declared.insert(key.clone());
                    }
                    None => keys.dynamic = true,
                }
            }

            for (name, key, _) in literal_uses(&analysis) {
                if name == "set" {
                    written.insert(key);
                } else {
                    read.insert(key);
                }
            }
        }

        keys.stored = read.intersection(&written).cloned().collect();
        keys
    }

    /// Every key the plugin declares or keeps itself.
    pub fn names(self) -> Vec<String> {
        self.declared.union(&self.stored).cloned().collect()
    }

    pub fn of_plugin(root: &Path, files: &Files) -> Self {
        let sources: Vec<String> = files
            .lua_files(root)
            .iter()
            .filter_map(|path| files.read(path))
            .collect();

        Self::collect(
            &files.read(&root.join(SETTINGS)).unwrap_or_default(),
            sources.iter().map(String::as_str),
        )
    }

    pub fn problems(&self, source: &str) -> Vec<Problem> {
        if self.dynamic {
            return Vec::new();
        }

        literal_uses(&analyse(source))
            .into_iter()
            .filter(|(_, key, _)| !self.declared.contains(key) && !self.stored.contains(key))
            .filter_map(|(_, key, span)| {
                let meant = suggest::closest(&key, self.declared.iter().map(String::as_str))?;

                Some(
                    Problem::new(
                        source[..span.start].matches('\n').count() + 1,
                        Severity::Warning,
                        format!("no setting is called '{key}'{}", suggest::question(meant)),
                    )
                    .with_fix(Fix {
                        start: span.start,
                        end: span.end,
                        replacement: meant.to_owned(),
                        title: None,
                    }),
                )
            })
            .collect()
    }
}
