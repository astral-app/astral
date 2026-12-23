use std::collections::{BTreeMap, BTreeSet};

use saphyr::{LoadableYamlNode, Yaml};

const CONTEXTS: [&str; 12] = [
    "github", "env", "vars", "job", "jobs", "steps", "runner", "secrets", "strategy", "matrix",
    "needs", "inputs",
];

const FUNCTIONS: [&str; 14] = [
    "contains",
    "startsWith",
    "endsWith",
    "format",
    "join",
    "toJSON",
    "fromJSON",
    "hashFiles",
    "success",
    "always",
    "cancelled",
    "failure",
    "case",
    "toJson",
];

const LITERALS: [&str; 3] = ["true", "false", "null"];
const HOSTED_RUNNER_PREFIXES: [&str; 3] = ["ubuntu-", "macos-", "windows-"];
const PINNED_SHA_LENGTH: usize = 40;

struct Job<'a> {
    id: String,
    body: &'a Yaml<'a>,
}

fn text<'a>(node: &'a Yaml<'a>) -> Option<&'a str> {
    node.as_str()
}

fn get<'a>(node: &'a Yaml<'a>, key: &str) -> Option<&'a Yaml<'a>> {
    node.as_mapping_get(key)
}

fn names(node: Option<&Yaml>) -> Vec<String> {
    match node {
        Some(value) if value.is_sequence() => value
            .as_sequence()
            .into_iter()
            .flatten()
            .filter_map(Yaml::as_str)
            .map(str::to_owned)
            .collect(),
        Some(value) => value.as_str().map(str::to_owned).into_iter().collect(),
        None => Vec::new(),
    }
}

pub fn expressions(value: &str) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    let mut rest = value;

    while let Some(start) = rest.find("${{") {
        let after = &rest[start + 3..];
        let end = after
            .find("}}")
            .ok_or_else(|| format!("unclosed expression in `{value}`"))?;
        found.push(after[..end].trim().to_owned());
        rest = &after[end + 2..];
    }

    Ok(found)
}

pub struct Reference {
    pub name: String,
    pub path: Vec<String>,
    pub called: bool,
}

pub fn references(expression: &str) -> Vec<Reference> {
    let bytes = expression.as_bytes();
    let mut found = Vec::new();
    let mut index = 0;
    let mut quoted = false;

    while index < bytes.len() {
        let byte = bytes[index];

        if byte == b'\'' {
            quoted = !quoted;
            index += 1;
            continue;
        }

        let starts = byte.is_ascii_alphabetic() || byte == b'_';
        let after_dot = index > 0 && bytes[index - 1] == b'.';
        let in_word =
            index > 0 && (bytes[index - 1].is_ascii_alphanumeric() || bytes[index - 1] == b'_');

        if quoted || !starts || after_dot || in_word {
            index += 1;
            continue;
        }

        let mut path = Vec::new();
        let mut cursor = index;

        loop {
            let begin = cursor;

            while cursor < bytes.len()
                && (bytes[cursor].is_ascii_alphanumeric() || matches!(bytes[cursor], b'_' | b'-'))
            {
                cursor += 1;
            }

            path.push(expression[begin..cursor].to_owned());

            if cursor < bytes.len()
                && bytes[cursor] == b'.'
                && cursor + 1 < bytes.len()
                && bytes[cursor + 1] != b'*'
            {
                cursor += 1;
                continue;
            }

            break;
        }

        let called = expression[cursor..].trim_start().starts_with('(');
        let name = path.remove(0);
        found.push(Reference { name, path, called });
        index = cursor;
    }

    found
}

fn check_reference(
    reference: &Reference,
    steps: &BTreeSet<String>,
    needs: &BTreeSet<String>,
) -> Option<String> {
    let name = reference.name.as_str();

    if reference.called {
        return (!FUNCTIONS.contains(&name)).then(|| format!("unknown function `{name}()`"));
    }

    if LITERALS.contains(&name) {
        return None;
    }

    if !CONTEXTS.contains(&name) {
        return Some(format!("unknown context `{name}`"));
    }

    let first = reference.path.first()?;

    match name {
        "steps" if !steps.contains(first) => Some(format!("no step with id `{first}` in this job")),
        "needs" if !needs.contains(first) => {
            Some(format!("`needs.{first}` is not in this job's needs"))
        }
        _ => None,
    }
}

fn walk<'a>(node: &'a Yaml<'a>, key: &str, visit: &mut dyn FnMut(&str, &str)) {
    if let Some(value) = text(node) {
        visit(key, value);
    } else if let Some(mapping) = node.as_mapping() {
        for (child_key, child) in mapping {
            walk(child, child_key.as_str().unwrap_or(key), visit);
        }
    } else if let Some(sequence) = node.as_sequence() {
        for child in sequence {
            walk(child, key, visit);
        }
    }
}

fn check_expressions(
    job: &Job,
    steps: &BTreeSet<String>,
    needs: &BTreeSet<String>,
    problems: &mut Vec<String>,
) {
    walk(job.body, "", &mut |key, value| {
        let found = match expressions(value) {
            Ok(found) if found.is_empty() && key == "if" => vec![value.to_owned()],
            Ok(found) => found,
            Err(error) => {
                problems.push(format!("job `{}`: {error}", job.id));
                return;
            }
        };

        for expression in found {
            for reference in references(&expression) {
                if let Some(problem) = check_reference(&reference, steps, needs) {
                    problems.push(format!("job `{}`: {problem} in `{expression}`", job.id));
                }
            }
        }
    });
}

fn pinned(action: &str) -> bool {
    if ["./", "$/", "docker://"]
        .iter()
        .any(|local| action.starts_with(local))
    {
        return true;
    }

    action.rsplit_once('@').is_some_and(|(_, reference)| {
        reference.len() == PINNED_SHA_LENGTH
            && reference.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

const WAITS: [&str; 3] = ["wait", "wait-all", "cancel"];

fn flat_steps<'a>(job: &'a Yaml<'a>) -> Vec<&'a Yaml<'a>> {
    get(job, "steps")
        .and_then(Yaml::as_sequence)
        .into_iter()
        .flatten()
        .flat_map(
            |step| match get(step, "parallel").and_then(Yaml::as_sequence) {
                Some(group) => group.iter().collect(),
                None => vec![step],
            },
        )
        .collect()
}

fn check_steps(job: &Job, problems: &mut Vec<String>) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();

    for (index, step) in flat_steps(job.body).into_iter().enumerate() {
        if WAITS.iter().any(|key| get(step, key).is_some()) {
            continue;
        }

        let label = format!("job `{}` step {}", job.id, index + 1);
        let uses = get(step, "uses").and_then(text);
        let run = get(step, "run");

        match (uses, run) {
            (Some(_), Some(_)) => problems.push(format!("{label}: has both `uses` and `run`")),
            (None, None) => problems.push(format!("{label}: needs `uses` or `run`")),
            _ => {}
        }

        if let Some(action) = uses
            && !pinned(action)
        {
            problems.push(format!("{label}: pin `{action}` to a full commit SHA"));
        }

        if let Some(id) = get(step, "id").and_then(text)
            && !ids.insert(id.to_owned())
        {
            problems.push(format!("{label}: step id `{id}` is used twice"));
        }
    }

    ids
}

fn check_runner(job: &Job, self_hosted: &[String], problems: &mut Vec<String>) {
    if get(job.body, "uses").is_some() {
        return;
    }

    let Some(runs_on) = get(job.body, "runs-on") else {
        problems.push(format!("job `{}`: needs `runs-on`", job.id));
        return;
    };

    for label in names(Some(runs_on)) {
        let known = label.contains("${{")
            || label == "self-hosted"
            || HOSTED_RUNNER_PREFIXES
                .iter()
                .any(|prefix| label.starts_with(prefix))
            || self_hosted.contains(&label);

        if !known {
            problems.push(format!(
                "job `{}`: unknown runner label `{label}` (add self-hosted labels to .github/runners.toml)",
                job.id
            ));
        }
    }
}

fn reaches(
    from: &str,
    target: &str,
    graph: &BTreeMap<String, Vec<String>>,
    seen: &mut BTreeSet<String>,
) -> bool {
    graph.get(from).into_iter().flatten().any(|next| {
        next == target || (seen.insert(next.clone()) && reaches(next, target, graph, seen))
    })
}

pub fn lint(file: &str, source: &str, self_hosted: &[String]) -> Vec<String> {
    let documents = match Yaml::load_from_str(source) {
        Ok(documents) => documents,
        Err(error) => return vec![format!("{file}: {error}")],
    };

    let Some(root) = documents.first() else {
        return vec![format!("{file}: empty workflow")];
    };

    let mut problems = Vec::new();

    if get(root, "on").is_none() {
        problems.push("needs an `on` trigger".to_owned());
    }

    let jobs: Vec<Job> = get(root, "jobs")
        .and_then(Yaml::as_mapping)
        .into_iter()
        .flatten()
        .filter_map(|(id, body)| {
            Some(Job {
                id: id.as_str()?.to_owned(),
                body,
            })
        })
        .collect();

    if jobs.is_empty() {
        problems.push("needs at least one job".to_owned());
    }

    let ids: BTreeSet<String> = jobs.iter().map(|job| job.id.clone()).collect();
    let mut graph = BTreeMap::new();

    for job in &jobs {
        let needs: BTreeSet<String> = names(get(job.body, "needs")).into_iter().collect();

        for need in needs.iter().filter(|need| !ids.contains(*need)) {
            problems.push(format!("job `{}`: needs unknown job `{need}`", job.id));
        }

        graph.insert(job.id.clone(), needs.iter().cloned().collect::<Vec<_>>());
        check_runner(job, self_hosted, &mut problems);
        let steps = check_steps(job, &mut problems);
        check_expressions(job, &steps, &needs, &mut problems);
    }

    for job in &jobs {
        if reaches(&job.id, &job.id, &graph, &mut BTreeSet::new()) {
            problems.push(format!("job `{}`: its needs form a cycle", job.id));
        }
    }

    problems
        .into_iter()
        .map(|problem| format!("{file}: {problem}"))
        .collect()
}
