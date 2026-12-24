use std::path::Path;

use astral_core::lua::api::Mode;
use astral_core::lua::handle::{Lua, OwnedLua};
use astral_lint::lint::{ApiEntries, Severity};
use astral_lsp::workspace::lua_files;
use astral_tools_build::{problems, repo};

use crate::plugin_tests::{open_libraries, run_harness};

const LANGUAGES: [&str; 2] = ["lua", "pluto"];
const REFUSED: &str = "refused: ";
const PRINTED: &str = "ASTRAL_EXAMPLE_PRINTED";
const PRINT: &str = "ASTRAL_EXAMPLE_PRINTED = '' print = function(...) local parts = { ... } for index = 1, select('#', ...) do parts[index] = tostring(parts[index]) end ASTRAL_EXAMPLE_PRINTED = ASTRAL_EXAMPLE_PRINTED .. table.concat(parts, ' ') .. '\\n' end ";

/// A code block, with the line of the file its code starts on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Example {
    pub line: usize,
    pub code: String,
}

struct Claims<'c> {
    printed: Vec<&'c str>,
    refused: Option<&'c str>,
}

struct Outcome {
    printed: String,
    error: Option<String>,
}

fn language_of(line: &str) -> Option<&str> {
    line.trim_start()
        .strip_prefix("```")
        .map(|rest| rest.split_whitespace().next().unwrap_or_default())
}

/// The Lua code blocks of a page, without the indentation of a list they are in.
pub fn in_page(text: &str) -> Vec<Example> {
    let mut found = Vec::new();
    let mut open: Option<(bool, Example)> = None;

    for (index, line) in text.lines().enumerate() {
        match (&mut open, language_of(line)) {
            (None, Some(language)) => {
                let example = Example {
                    line: index + 2,
                    code: String::new(),
                };

                open = Some((LANGUAGES.contains(&language), example));
            }
            (Some(_), Some(_)) => {
                found.extend(
                    open.take()
                        .filter(|(is_lua, _)| *is_lua)
                        .map(|(_, example)| example),
                );
            }
            (Some((_, example)), None) => {
                example.code.push_str(line);
                example.code.push('\n');
            }
            (None, None) => {}
        }
    }

    found
}

/// The Lua code blocks in the `---` notes of a Lua file.
pub fn in_notes(source: &str) -> Vec<Example> {
    let notes: Vec<&str> = source
        .lines()
        .map(|line| {
            line.trim_start()
                .strip_prefix("---")
                .map_or("", |note| note.strip_prefix(' ').unwrap_or(note))
        })
        .collect();

    in_page(&notes.join("\n"))
}

fn claims(code: &str) -> Claims<'_> {
    let mut found = Claims {
        printed: Vec::new(),
        refused: None,
    };

    for line in code.lines().filter(|line| line.starts_with("print(")) {
        let Some((_, claim)) = line.rsplit_once(") -- ") else {
            continue;
        };

        match claim.strip_prefix(REFUSED) {
            Some(message) => found.refused = Some(message.trim()),
            None => found.printed.push(claim.trim()),
        }
    }

    found
}

impl Claims<'_> {
    fn is_empty(&self) -> bool {
        self.printed.is_empty() && self.refused.is_none()
    }

    fn problem(&self, outcome: &Outcome) -> Option<String> {
        match (self.refused, &outcome.error) {
            (None, Some(error)) => return Some(error.clone()),
            (Some(wanted), None) => return Some(format!("nothing was refused with {wanted:?}")),
            (Some(wanted), Some(error)) if !error.contains(wanted) => {
                return Some(format!("refused with {error:?}, not {wanted:?}"));
            }
            _ => {}
        }

        let printed: Vec<&str> = outcome.printed.lines().map(str::trim).collect();

        (printed != self.printed).then(|| format!("printed {printed:?}, not {:?}", self.printed))
    }
}

fn printed(lua: &mut Lua) -> String {
    lua.get_global(PRINTED);
    lua.text(-1).unwrap_or_default()
}

fn run(code: &str) -> Outcome {
    let mut lua = OwnedLua::new();
    open_libraries(&mut lua);

    let source = format!("{PRINT}{code}");
    let ran = lua.load(source.as_bytes(), "=example", Mode::Text) && lua.pcall(0, 0);
    let error = (!ran).then(|| lua.text(-1).unwrap_or_default());

    Outcome {
        printed: printed(&mut lua),
        error,
    }
}

/// The example without a line that says it is refused, when the compiler already refuses it that way.
fn without_refused(example: &Example, problems: &[(usize, String)]) -> Option<Example> {
    let mut lines: Vec<&str> = example.code.lines().collect();
    let index = problems.iter().find_map(|(line, message)| {
        let index = line - example.line;
        let refused = claims(lines.get(index)?).refused?;

        message.contains(refused).then_some(index)
    })?;
    lines[index] = "";

    Some(Example {
        line: example.line,
        code: lines.join("\n"),
    })
}

/// What is wrong with an example of a page, with the lines of that page.
pub fn page_problems(example: &Example, entries: &ApiEntries) -> Vec<(usize, String)> {
    let problems: Vec<(usize, String)> = crate::lsp::diagnostics(&example.code, entries)
        .into_iter()
        .filter(|problem| problem.severity == Severity::Error)
        .map(|problem| (example.line + problem.line - 1, problem.message))
        .collect();

    if let Some(rest) = without_refused(example, &problems) {
        return page_problems(&rest, entries);
    }

    let claims = claims(&example.code);

    if !problems.is_empty() || claims.is_empty() {
        return problems;
    }

    claims
        .problem(&run(&example.code))
        .map(|problem| (example.line, problem))
        .into_iter()
        .collect()
}

/// Checks the syntax and API names of the examples in `files`, and runs those that say what they print.
pub fn check(files: &[String]) -> Result<(), String> {
    let entries = astral_lsp::lint_entries();

    problems::check_files("examples", files, |text| {
        in_page(text)
            .iter()
            .flat_map(|example| page_problems(example, &entries))
            .collect()
    })
}

pub fn check_docs() -> Result<(), String> {
    check(&repo::tracked_files(&["docs/*.md", "docs/*.mdx"])?)
}

fn without_exports(source: &str) -> &str {
    source
        .rfind("\nreturn ")
        .filter(|start| !source[*start..].contains("\nend"))
        .map_or(source, |start| &source[..=start])
}

fn run_noted(folder: &Path, main: &Path, source: &str, example: &Example) -> Result<(), String> {
    let driver = std::env::temp_dir().join(format!(
        "astral-example-{}-{}-{}.lua",
        std::process::id(),
        folder.file_name().unwrap_or_default().to_string_lossy(),
        example.line
    ));
    let platform = astral_core::lua::platform_constants::current();

    std::fs::write(
        &driver,
        format!("{PRINT}{}\n{}", without_exports(source), example.code),
    )
    .map_err(|error| format!("Failed to write an example: {error}"))?;

    let (error, printed) = match run_harness(folder, &driver, main, platform, Some(PRINTED)) {
        Ok(printed) => (None, printed),
        Err((error, printed)) => (Some(error), printed),
    };

    let _ = std::fs::remove_file(&driver);

    let outcome = Outcome {
        printed: printed.unwrap_or_default(),
        error,
    };

    claims(&example.code).problem(&outcome).map_or(Ok(()), Err)
}

/// Runs the examples above the functions of an addon, each with the names of the file it is in.
pub fn run_folder(folder: &Path, main: &Path) -> Result<usize, String> {
    let mut count = 0;

    for file in lua_files(folder) {
        let source = repo::read(&file)?;
        let name = file.strip_prefix(folder).unwrap_or(&file).display();

        for example in in_notes(&source) {
            run_noted(folder, main, &source, &example)
                .map_err(|error| format!("{name}:{}: {error}", example.line))?;
            count += 1;
        }
    }

    Ok(count)
}
