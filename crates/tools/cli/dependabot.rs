use serde_json::{Value, json};

const USAGE: &str = "usage: astral dependabot merge [--all] (reads GITHUB_REPOSITORY, GH_TOKEN, HEAD_SHA and HEAD_BRANCH)";

const CI_WORKFLOW: &str = "ci.yml";

const MERGE_JOB: &str = "Merge dependency updates once checks pass";

const SAFE_UPDATES: [&str; 2] = ["version-update:semver-patch", "version-update:semver-minor"];

const PASSING_CONCLUSIONS: [&str; 3] = ["success", "skipped", "neutral"];

const PAGE_SIZE: usize = 100;

const MAX_PAGES: usize = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRun {
    pub name: String,
    pub status: String,
    pub conclusion: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Merge,
    NoMetadata,
    MajorUpdate(Vec<String>),
    Running,
    Failing(Vec<String>),
}

pub fn update_types(message: &str) -> Vec<String> {
    let mut types: Vec<String> = message
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("update-type:"))
        .map(|kind| kind.trim().to_owned())
        .filter(|kind| !kind.is_empty())
        .collect();

    types.sort();
    types.dedup();

    types
}

fn failing(runs: &[CheckRun]) -> Vec<String> {
    runs.iter()
        .filter(|run| {
            let conclusion = run.conclusion.as_deref().unwrap_or("none");

            !PASSING_CONCLUSIONS.contains(&conclusion)
        })
        .map(|run| {
            format!(
                "{} {}",
                run.conclusion.as_deref().unwrap_or("none"),
                run.name
            )
        })
        .collect()
}

/// `ci` is the newest run of the whole CI workflow. Its jobs appear one after another, so only the run itself
/// tells that none is still to come.
pub fn verdict(message: &str, runs: &[CheckRun], ci: Option<&CheckRun>) -> Verdict {
    let types = update_types(message);

    if types.is_empty() {
        return Verdict::NoMetadata;
    }

    if types
        .iter()
        .any(|kind| !SAFE_UPDATES.contains(&kind.as_str()))
    {
        return Verdict::MajorUpdate(types);
    }

    let runs: Vec<CheckRun> = runs
        .iter()
        .filter(|run| run.name != MERGE_JOB)
        .cloned()
        .collect();

    if runs.is_empty() || runs.iter().any(|run| run.status != "completed") {
        return Verdict::Running;
    }

    let failed = failing(&runs);

    if !failed.is_empty() {
        Verdict::Failing(failed)
    } else if ci.is_some_and(|run| {
        run.status == "completed" && run.conclusion.as_deref() == Some("success")
    }) {
        Verdict::Merge
    } else {
        Verdict::Running
    }
}

struct GitHub {
    api: String,
    repository: String,
    token: String,
}

fn environment(name: &str) -> Result<String, String> {
    std::env::var(name).map_err(|_| format!("{name} is not set; {USAGE}"))
}

impl GitHub {
    fn from_environment() -> Result<GitHub, String> {
        Ok(GitHub {
            api: std::env::var("GITHUB_API_URL")
                .unwrap_or_else(|_| "https://api.github.com".to_owned()),
            repository: environment("GITHUB_REPOSITORY")?,
            token: environment("GH_TOKEN")?,
        })
    }

    fn url(&self, path: &str) -> String {
        format!("{}/repos/{}/{path}", self.api, self.repository)
    }

    fn request(
        &self,
        method: &str,
        path: &str,
        body: String,
    ) -> Result<ureq::http::Response<ureq::Body>, String> {
        let request = ureq::http::Request::builder()
            .method(method)
            .uri(self.url(path))
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "astral-dependabot")
            .header("Content-Type", "application/json")
            .body(body)
            .map_err(|error| error.to_string())?;
        ureq::run(request).map_err(|error| error.to_string())
    }

    fn get(&self, path: &str) -> Result<Value, String> {
        self.request("GET", path, String::new())
            .map_err(|error| format!("Failed to read {path}: {error}"))?
            .into_body()
            .into_with_config()
            .limit(u64::MAX)
            .read_to_string()
            .map_err(|error| format!("Failed to read {path}: {error}"))
            .and_then(|body| {
                serde_json::from_str(&body)
                    .map_err(|error| format!("Failed to parse {path}: {error}"))
            })
    }

    fn pages(&self, path: &str, field: Option<&str>) -> Result<Vec<Value>, String> {
        let mut items = Vec::new();

        for page in 1..=MAX_PAGES {
            let separator = if path.contains('?') { '&' } else { '?' };
            let body = self.get(&format!(
                "{path}{separator}per_page={PAGE_SIZE}&page={page}"
            ))?;

            let list = match field {
                Some(field) => body.get(field).cloned().unwrap_or(Value::Null),
                None => body,
            };

            let batch = list.as_array().cloned().unwrap_or_default();
            let done = batch.len() < PAGE_SIZE;

            items.extend(batch);

            if done {
                break;
            }
        }

        Ok(items)
    }
}

fn text(value: &Value, pointer: &str) -> String {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn pull_request(github: &GitHub, branch: &str, sha: &str) -> Result<Option<u64>, String> {
    let owner = github.repository.split('/').next().unwrap_or_default();
    let pulls = github.pages(&format!("pulls?state=open&head={owner}:{branch}"), None)?;

    Ok(pulls
        .iter()
        .find(|pull| {
            text(pull, "/user/login") == "dependabot[bot]" && text(pull, "/head/sha") == sha
        })
        .and_then(|pull| pull.get("number").and_then(Value::as_u64)))
}

fn check_runs(github: &GitHub, sha: &str) -> Result<Vec<CheckRun>, String> {
    let runs = github.pages(&format!("commits/{sha}/check-runs"), Some("check_runs"))?;

    Ok(runs.iter().map(check_run).collect())
}

fn check_run(run: &Value) -> CheckRun {
    CheckRun {
        name: text(run, "/name"),
        status: text(run, "/status"),
        conclusion: run
            .get("conclusion")
            .and_then(Value::as_str)
            .map(str::to_owned),
    }
}

fn newest_ci_run(github: &GitHub, sha: &str) -> Result<Option<CheckRun>, String> {
    let runs = github.get(&format!(
        "actions/workflows/{CI_WORKFLOW}/runs?head_sha={sha}&event=pull_request&per_page=1"
    ))?;

    Ok(runs.pointer("/workflow_runs/0").map(check_run))
}

fn merge_update(github: &GitHub, branch: &str, sha: &str) -> Result<(), String> {
    let Some(number) = pull_request(github, branch, sha)? else {
        println!("No open Dependabot pull request at {sha}.");

        return Ok(());
    };

    let message = text(&github.get(&format!("commits/{sha}"))?, "/commit/message");
    let runs = check_runs(github, sha)?;

    let ci = newest_ci_run(github, sha)?;

    match verdict(&message, &runs, ci.as_ref()) {
        Verdict::Merge => {
            github
                .request(
                    "PUT",
                    &format!("pulls/{number}/merge"),
                    json!({ "merge_method": "squash", "sha": sha }).to_string(),
                )
                .map_err(|error| format!("Failed to merge #{number}: {error}"))?;
            println!("Merged #{number}.");
        }
        Verdict::NoMetadata => {
            println!(
                "#{number} carries no update metadata and is not a submodule bump; leaving it for review."
            )
        }
        Verdict::MajorUpdate(types) => {
            println!(
                "#{number} includes a major or unknown update ({}); leaving it for review.",
                types.join(", ")
            )
        }
        Verdict::Running => println!("#{number} still has checks running; a later run merges it."),
        Verdict::Failing(failed) => {
            println!("#{number} has failing checks:\n{}", failed.join("\n"))
        }
    }

    Ok(())
}

fn merge(arguments: &[String]) -> Result<(), String> {
    let github = GitHub::from_environment()?;

    match arguments {
        [] => merge_update(
            &github,
            &environment("HEAD_BRANCH")?,
            &environment("HEAD_SHA")?,
        ),
        [all] if all == "--all" => {
            for pull in github.pages("pulls?state=open", None)? {
                if text(&pull, "/user/login") == "dependabot[bot]"
                    && text(&pull, "/head/repo/full_name") == github.repository
                {
                    merge_update(
                        &github,
                        &text(&pull, "/head/ref"),
                        &text(&pull, "/head/sha"),
                    )?;
                }
            }

            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments.split_first() {
        Some((command, rest)) if command == "merge" => merge(rest),
        _ => Err(USAGE.into()),
    }
}
