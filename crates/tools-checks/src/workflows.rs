use crate::{changes, workflow_lint, yaml_format};
use astral_tools_build::repo::{self, strings};

const RUNNERS: &str = ".github/runners.toml";

pub fn is_workflow_yaml(path: &str) -> bool {
    let extension = repo::extension(path);
    (extension == "yml" || extension == "yaml") && path.starts_with(".github/")
}

fn yaml_files() -> Result<Vec<String>, String> {
    repo::tracked_files(&[".github/*.yml", ".github/*.yaml"])
}

fn self_hosted_labels() -> Result<Vec<String>, String> {
    let text = repo::read(&repo::path(&[RUNNERS]))?;
    let table: toml::Table = text
        .parse()
        .map_err(|error| format!("{RUNNERS}: {error}"))?;
    Ok(table
        .get("self_hosted")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_str)
        .map(str::to_owned)
        .collect())
}

/// What the security scan's findings depend on. CI on main, which compares with nothing, always scans.
const SCANNED: [&str; 3] = [".github/", "action.yml", "crates/tools-checks/"];

fn report(problems: &[String]) -> Result<(), String> {
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("workflows:\n{}", problems.join("\n")))
    }
}

pub fn lint(files: &[String]) -> Result<(), String> {
    let labels = self_hosted_labels()?;
    let mut problems = Vec::new();
    let mut has_automation = false;

    for file in files {
        let text = repo::read(&repo::path(&[file]))?;
        problems.extend(yaml_format::problems(file, &text));

        if file.starts_with(".github/workflows/") {
            problems.extend(workflow_lint::lint(file, &text, &labels));
        }

        has_automation |=
            file.starts_with(".github/workflows/") || file.starts_with(".github/actions/");
    }

    report(&problems)?;

    if has_automation && changes::touches(&SCANNED) {
        repo::run(
            &repo::path(&[]),
            "zizmor",
            &strings(&[
                "--offline",
                "--quiet",
                ".github/workflows",
                ".github/actions",
            ]),
        )?;
    }

    space(files, true)
}

pub fn lint_all() -> Result<(), String> {
    let files = yaml_files()?;

    if files.is_empty() {
        Ok(())
    } else {
        lint(&files)
    }
}

pub fn format_all() -> Result<(), String> {
    let files = yaml_files()?;

    for file in &files {
        let path = repo::path(&[file]);
        let text = repo::read(&path)?;
        let formatted = yaml_format::format_yaml(&text);

        if formatted != text {
            std::fs::write(&path, formatted).map_err(|error| format!("{file}: {error}"))?;
        }
    }

    space(&files, false)
}

struct Block {
    child_indent: usize,
    seen: bool,
    item: bool,
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn is_block_child(line: &str, block: &Block) -> bool {
    let trimmed = line.trim();

    if indent_of(line) != block.child_indent || trimmed.starts_with('#') {
        return false;
    }

    if block.item {
        trimmed.starts_with("- ")
    } else {
        trimmed.ends_with(':') || trimmed.contains(": ")
    }
}

fn with_blank_before_comments(out: &mut Vec<String>) {
    let mut at = out.len();

    while at > 0 && out[at - 1].trim().starts_with('#') {
        at -= 1;
    }

    if at == 0 || out[at - 1].trim().is_empty() {
        return;
    }

    out.insert(at, String::new());
}

pub fn space_workflow(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut blocks: Vec<Block> = Vec::new();
    let mut pending: Option<(usize, bool)> = None;

    for line in text.split('\n') {
        let trimmed = line.trim();

        if trimmed.is_empty() {
            out.push(line.to_owned());
            continue;
        }

        let indent = indent_of(line);

        if let Some((opener, item)) = pending.take()
            && indent > opener
        {
            blocks.push(Block {
                child_indent: indent,
                seen: false,
                item,
            });
        }

        while blocks
            .last()
            .is_some_and(|block| indent < block.child_indent)
        {
            blocks.pop();
        }

        if let Some(block) = blocks.last_mut()
            && is_block_child(line, block)
        {
            if block.seen {
                with_blank_before_comments(&mut out);
            }

            block.seen = true;
        }

        match trimmed {
            "steps:" => pending = Some((indent, true)),
            "jobs:" => pending = Some((indent, false)),
            _ => {}
        }

        out.push(line.to_owned());
    }

    out.join("\n")
}

fn space(files: &[String], check: bool) -> Result<(), String> {
    for file in files
        .iter()
        .filter(|file| file.starts_with(".github/workflows/"))
    {
        let path = repo::path(&[file]);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("failed to read workflow {file}: {error}"))?;
        let spaced = space_workflow(&text);

        if spaced == text {
            continue;
        }

        if check {
            return Err(format!(
                "{file}: separate each job and step with a blank line (run astral format)"
            ));
        }

        std::fs::write(&path, spaced)
            .map_err(|error| format!("failed to write workflow {file}: {error}"))?;
    }

    Ok(())
}
