use std::collections::BTreeMap;

use astral_tools_build::flags::Flags;
use astral_tools_build::repo;
use saphyr::{LoadableYamlNode, Yaml};

const WORKFLOWS: &str = ".github/workflows";
const DEFAULT_IMAGE: &str = "ghcr.io/astral-app/astral-ci:base";
const WORKSPACE: &str = "/work";
const RUNNER_TEMP: &str = "/tmp/runner";
const STEP_FILES: &str = "/tmp/runner/github";

pub struct Context {
    pub job: String,
    pub sha: String,
    pub matrix: BTreeMap<String, String>,
}

pub struct Step {
    pub name: String,
    pub run: String,
    pub env: BTreeMap<String, String>,
    pub directory: Option<String>,
    pub condition: Option<String>,
}

pub struct Plan {
    pub workflow: String,
    pub image: String,
    pub env: BTreeMap<String, String>,
    pub steps: Vec<Step>,
    pub skipped: Vec<String>,
    pub unknown: Vec<String>,
}

fn get<'a>(node: &'a Yaml<'a>, key: &str) -> Option<&'a Yaml<'a>> {
    node.as_mapping_get(key)
}

fn text(node: Option<&Yaml>) -> Option<String> {
    let node = node?;

    node.as_str()
        .map(str::to_owned)
        .or_else(|| node.as_integer().map(|number| number.to_string()))
        .or_else(|| node.as_bool().map(|flag| flag.to_string()))
        .or_else(|| node.as_floating_point().map(|number| number.to_string()))
}

fn value_of(expression: &str, context: &Context) -> Option<String> {
    let expression = expression.trim();

    if let Some(key) = expression.strip_prefix("matrix.") {
        return context.matrix.get(key).cloned();
    }

    if let Some(key) = expression.strip_prefix("env.") {
        return Some(format!("${{{key}}}"));
    }

    match expression {
        "github.workspace" => Some(WORKSPACE.to_owned()),
        "runner.temp" => Some(RUNNER_TEMP.to_owned()),
        "github.sha" => Some(context.sha.clone()),
        "github.job" => Some(context.job.clone()),
        "github.ref" => Some("refs/heads/main".to_owned()),
        "github.ref_name" => Some("main".to_owned()),
        "github.event_name" => Some("workflow_dispatch".to_owned()),
        "github.repository" => Some("astral-app/astral".to_owned()),
        "runner.os" => Some("Linux".to_owned()),
        "runner.arch" => Some("X64".to_owned()),
        "true" | "false" => Some(expression.to_owned()),
        _ => None,
    }
}

pub fn substitute(value: &str, context: &Context, unknown: &mut Vec<String>) -> String {
    let mut out = String::new();
    let mut rest = value;

    while let Some(start) = rest.find("${{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 3..];
        let Some(end) = after.find("}}") else {
            out.push_str(&rest[start..]);
            return out;
        };
        let expression = &after[..end];

        match value_of(expression, context) {
            Some(value) => out.push_str(&value),
            None => {
                let trimmed = expression.trim().to_owned();

                if !unknown.contains(&trimmed) {
                    unknown.push(trimmed);
                }
            }
        }

        rest = &after[end + 2..];
    }

    out.push_str(rest);
    out
}

fn environment(
    node: Option<&Yaml>,
    context: &Context,
    unknown: &mut Vec<String>,
) -> BTreeMap<String, String> {
    node.and_then(Yaml::as_mapping)
        .into_iter()
        .flatten()
        .filter_map(|(key, value)| {
            let key = key.as_str()?.to_owned();
            let value = text(Some(value)).unwrap_or_default();

            Some((key, substitute(&value, context, unknown)))
        })
        .collect()
}

fn image_of(job: &Yaml) -> String {
    let container = get(job, "container");

    container
        .and_then(|container| get(container, "image"))
        .and_then(Yaml::as_str)
        .or_else(|| container.and_then(Yaml::as_str))
        .unwrap_or(DEFAULT_IMAGE)
        .to_owned()
}

fn step_of(index: usize, step: &Yaml, context: &Context, plan: &mut Plan) {
    let name = text(get(step, "name"))
        .or_else(|| text(get(step, "uses")))
        .unwrap_or_else(|| format!("step {}", index + 1));

    let Some(run) = text(get(step, "run")) else {
        plan.skipped.push(name);
        return;
    };

    let run = substitute(&run, context, &mut plan.unknown);
    let env = environment(get(step, "env"), context, &mut plan.unknown);
    let directory = text(get(step, "working-directory"))
        .map(|directory| substitute(&directory, context, &mut plan.unknown));
    let condition = text(get(step, "if"));

    plan.steps.push(Step {
        name,
        run,
        env,
        directory,
        condition,
    });
}

pub fn plan_job(workflow: &str, source: &str, context: &Context) -> Result<Option<Plan>, String> {
    let documents = Yaml::load_from_str(source).map_err(|error| format!("{workflow}: {error}"))?;
    let Some(root) = documents.first() else {
        return Ok(None);
    };
    let Some(job) = get(root, "jobs").and_then(|jobs| get(jobs, &context.job)) else {
        return Ok(None);
    };
    let mut plan = Plan {
        workflow: workflow.to_owned(),
        image: image_of(job),
        env: BTreeMap::new(),
        steps: Vec::new(),
        skipped: Vec::new(),
        unknown: Vec::new(),
    };

    plan.env = environment(get(root, "env"), context, &mut plan.unknown);
    plan.env
        .extend(environment(get(job, "env"), context, &mut plan.unknown));

    for (index, step) in get(job, "steps")
        .and_then(Yaml::as_sequence)
        .into_iter()
        .flatten()
        .enumerate()
    {
        step_of(index, step, context, &mut plan);
    }

    Ok(Some(plan))
}

fn quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn exports(env: &BTreeMap<String, String>) -> String {
    env.iter()
        .map(|(key, value)| format!("export {key}={}\n", quoted(value)))
        .collect()
}

pub fn script(plan: &Plan) -> String {
    let mut out = String::from("set -eo pipefail\n");
    out.push_str(&format!(
        "mkdir -p {STEP_FILES}\nexport GITHUB_WORKSPACE={WORKSPACE} RUNNER_TEMP={RUNNER_TEMP} CI=true GITHUB_ACTIONS=true\nexport GITHUB_ENV={STEP_FILES}/env GITHUB_PATH={STEP_FILES}/path GITHUB_OUTPUT={STEP_FILES}/output GITHUB_STEP_SUMMARY={STEP_FILES}/summary\ntouch \"$GITHUB_ENV\" \"$GITHUB_PATH\" \"$GITHUB_OUTPUT\" \"$GITHUB_STEP_SUMMARY\"\n"
    ));
    out.push_str(&exports(&plan.env));

    for step in &plan.steps {
        out.push_str(&format!(
            "\necho {}\n",
            quoted(&format!("::: {}", step.name))
        ));

        if let Some(condition) = &step.condition {
            out.push_str(&format!(
                "echo {}\n",
                quoted(&format!("    if: {condition}"))
            ));
        }

        out.push_str("(\n");
        out.push_str(&format!(
            "cd {}\n",
            quoted(&format!(
                "{WORKSPACE}/{}",
                step.directory.as_deref().unwrap_or_default()
            ))
        ));
        out.push_str(&exports(&step.env));
        out.push_str("bash -eo pipefail <<'ASTRAL_STEP'\n");
        out.push_str(step.run.trim_end());
        out.push_str("\nASTRAL_STEP\n)\n");
        out.push_str(
            "while IFS= read -r line; do [ -n \"$line\" ] && export \"$line\"; done < \"$GITHUB_ENV\"; : > \"$GITHUB_ENV\"\n",
        );
        out.push_str(
            "while IFS= read -r entry; do [ -n \"$entry\" ] && PATH=\"$entry:$PATH\"; done < \"$GITHUB_PATH\"; : > \"$GITHUB_PATH\"\n",
        );
    }

    out
}

fn workflow_files() -> Result<Vec<String>, String> {
    repo::tracked_files(&[".github/workflows/*.yml", ".github/workflows/*.yaml"])
}

fn find_plan(context: &Context, workflow: &str) -> Result<Plan, String> {
    let files = if workflow.is_empty() {
        workflow_files()?
    } else {
        vec![format!("{WORKFLOWS}/{workflow}")]
    };
    let mut found = Vec::new();

    for file in files {
        let source = repo::read(&repo::path(&[&file]))?;

        if let Some(plan) = plan_job(&file, &source, context)? {
            found.push(plan);
        }
    }

    match found.len() {
        0 => Err(format!("no workflow has a job named {}", context.job)),
        1 => Ok(found.remove(0)),
        _ => Err(format!(
            "several workflows have a job named {}; pass --workflow with one of: {}",
            context.job,
            found
                .iter()
                .map(|plan| plan.workflow.trim_start_matches(".github/workflows/"))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

fn matrix_of(pairs: &[String]) -> Result<BTreeMap<String, String>, String> {
    pairs
        .iter()
        .map(|pair| {
            pair.split_once('=')
                .map(|(key, value)| (key.to_owned(), value.to_owned()))
                .ok_or_else(|| format!("--matrix takes key=value, got {pair}"))
        })
        .collect()
}

fn report(plan: &Plan) {
    eprintln!("{} in {}", plan.workflow, plan.image);

    for name in &plan.skipped {
        eprintln!("  skipping action step: {name}");
    }

    for expression in &plan.unknown {
        eprintln!("  left empty: ${{{{ {expression} }}}}");
    }
}

fn run_job(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("ci run")
        .string("workflow", "")
        .string("image", "")
        .list("matrix")
        .boolean("dry-run")
        .parse(arguments)?;
    let [job] = flags.rest.as_slice() else {
        return Err("usage: ci run <job> [--workflow <file>] [--matrix key=value] [--image <ref>] [--dry-run]".into());
    };
    let context = Context {
        job: job.clone(),
        sha: repo::output(
            &repo::path(&[]),
            "git",
            &repo::strings(&["rev-parse", "HEAD"]),
        )
        .unwrap_or_default()
        .trim()
        .to_owned(),
        matrix: matrix_of(&flags.all("matrix"))?,
    };
    let mut plan = find_plan(&context, &flags.get("workflow"))?;

    if !flags.get("image").is_empty() {
        plan.image = flags.get("image");
    }

    report(&plan);
    let script = script(&plan);

    if flags.flag("dry-run") {
        println!("{script}");
        return Ok(());
    }

    let root = repo::text(&repo::path(&[]));
    let status = std::process::Command::new("docker")
        .args(["run", "--rm", "--volume"])
        .arg(format!("{root}:{WORKSPACE}"))
        .args(["--workdir", WORKSPACE, &plan.image, "bash", "-c", &script])
        .status()
        .map_err(|error| format!("docker: {error}"))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("job {} failed: {status}", context.job))
    }
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments.split_first() {
        Some((command, rest)) if command == "run" => run_job(rest),
        _ => Err("usage: ci run <job> [--workflow <file>] [--matrix key=value] [--image <ref>] [--dry-run]".into()),
    }
}
