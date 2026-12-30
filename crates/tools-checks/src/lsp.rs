use std::collections::BTreeMap;
use std::io::BufReader;
use std::path::Path;

use astral_core::lua::api::Mode;
use astral_core::lua::compiler::editor_warnings;
use astral_core::lua::sandbox::Sandbox;
use astral_lint::lint::{ApiEntries, Problem, Severity};

use astral_lsp::workspace::{Files, module_file, plugin_root};
use astral_lsp::{Server, toast_checks};
pub use astral_lsp::{ApiEntry, api_entries, completions, path_before, sdk_source};

const CHUNK: &[u8] = b"main.lua";
const SANDBOX_MEMORY: usize = 64 << 20;

const USAGE: &str = "usage: astral lsp                 language server on stdin and stdout
       astral lsp --check <files>   print the diagnostics the server would show";

fn compile_error(source: &str) -> Option<String> {
    Sandbox::new(SANDBOX_MEMORY, 1, 1)
        .load(source.as_bytes(), CHUNK, Mode::Text)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

pub fn syntax_error(source: &str) -> Option<String> {
    astral_lsp::syntax_error(source, compile_error)
}

pub fn diagnostics(source: &str, entries: &ApiEntries) -> Vec<Problem> {
    astral_lsp::diagnostics(source, entries, compile_error, &astral_lsp::infer::alone)
}

fn serve(version: &'static str, commands: Option<astral_lsp::Commands>) -> Result<(), String> {
    let mut input = BufReader::new(std::io::stdin().lock());
    let mut output = std::io::stdout().lock();

    let server = Server::new(compile_error, version).with_warnings(editor_warnings);

    let server = match commands {
        Some(commands) => server.with_commands(commands),
        None => server,
    };

    astral_lsp::serve(server, &mut input, &mut output);

    Ok(())
}

/// The other files of the addon that `path` is in.
fn modules_beside(path: &Path) -> impl Fn(&str) -> Option<String> {
    let root = plugin_root(path);

    move |module| std::fs::read_to_string(module_file(root.as_deref()?, module)).ok()
}

fn toast_problems(path: &Path, text: &str) -> Vec<Problem> {
    let translations = plugin_root(path)
        .map(|root| Files::new(&BTreeMap::new()).translations(&root))
        .unwrap_or_default();

    toast_checks::problems(text, &translations)
}

fn file_problems(files: &[String]) -> Result<Vec<(String, Problem)>, String> {
    let entries = astral_lsp::lint_entries();
    let mut found = Vec::new();

    for file in files {
        let path = astral_tools_build::repo::path(&[file.as_str()]);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("Failed to read {file}: {error}"))?;
        let warnings = editor_warnings(&text, file.contains("/tests/"));
        found.extend(
            astral_lsp::diagnostics(&text, &entries, compile_error, &modules_beside(&path))
                .into_iter()
                .chain(astral_lsp::warnings::problems(&text, &warnings))
                .chain(toast_problems(&path, &text))
                .map(|problem| (file.clone(), problem)),
        );
    }

    Ok(found)
}

fn failures(found: &[(String, Problem)]) -> Result<(), String> {
    let errors: Vec<String> = found
        .iter()
        .filter(|(_, problem)| problem.severity == Severity::Error)
        .map(|(file, problem)| format!("{file}:{}: {}", problem.line, problem.message))
        .collect();

    if errors.is_empty() {
        return Ok(());
    }

    Err(errors.join("\n"))
}

pub fn check_errors(files: &[String]) -> Result<(), String> {
    failures(&file_problems(files)?)
}

pub fn check_types(files: &[String]) -> Result<(), String> {
    let mut count = 0;

    for file in files {
        let path = astral_tools_build::repo::path(&[file.as_str()]);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("Failed to read {file}: {error}"))?;

        for problem in astral_lsp::types::type_problems(&text, &modules_beside(&path)) {
            println!("{file}:{}: {}", problem.line, problem.message);
            count += 1;
        }
    }

    match count {
        0 => Ok(()),
        _ => Err(format!("{count} type problems in {} files", files.len())),
    }
}

pub fn check_files(files: &[String]) -> Result<(), String> {
    let found = file_problems(files)?;

    for (file, problem) in found
        .iter()
        .filter(|(_, problem)| problem.severity != Severity::Error)
    {
        println!("{file}:{}: {}", problem.line, problem.message);
    }

    failures(&found)
}

pub fn run(arguments: &[String], version: &'static str) -> Result<(), String> {
    run_with_commands(arguments, version, None)
}

pub fn run_with_commands(
    arguments: &[String],
    version: &'static str,
    commands: Option<astral_lsp::Commands>,
) -> Result<(), String> {
    match arguments.first().map(String::as_str) {
        None => serve(version, commands),
        Some("--check") if arguments.len() > 1 => check_files(&arguments[1..]),
        _ => Err(USAGE.into()),
    }
}
