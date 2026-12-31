use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::issues::{GitHub, parse_timestamp};

const USAGE: &str =
    "usage: astral step-times [--at <time>] [--dry-run] (reads GITHUB_REPOSITORY and GH_TOKEN)";
const WORKFLOWS: [&str; 3] = ["ci.yml", "deploy.yml", "release.yml"];
const LABEL: &str = "slow-ci";
const TITLE: &str = "CI steps suddenly take far longer";
const DAY: i64 = 86_400;
const WEEK: i64 = 7 * DAY;
const RUNS_PER_DAY: usize = 12;
const FEWEST_NOW: usize = 5;
const FEWEST_BEFORE: usize = 5;
const TIMES_SLOWER: i64 = 3;
const SECONDS_SLOWER: i64 = 60;
/// Steps that wait on purpose, so their time says nothing about the work.
const WAITING_STEPS: [&str; 2] = ["Prefer an idle homelab runner", "Wait "];

/// Steps that stop early when the homelab takes the work over. Their own work counts only when the step after them ran.
const HANDED_OVER_STEPS: [&str; 1] = ["Archive the affected tests"];

/// One finished step of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timed {
    pub step: String,
    pub started: i64,
    pub seconds: i64,
}

/// A step whose last day is far above the week before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slower {
    pub step: String,
    pub before: i64,
    pub now: i64,
}

fn runner_kind(job: &Value) -> &'static str {
    let labels = job["labels"].as_array().into_iter().flatten();

    if labels.into_iter().any(|label| label == "self-hosted") {
        "homelab"
    } else {
        "GitHub"
    }
}

fn waits_on_purpose(step: &Value) -> bool {
    let name = step["name"].as_str().unwrap_or_default();

    WAITING_STEPS
        .iter()
        .any(|waiting| name.starts_with(waiting))
}

fn was_handed_over(step: &Value, next: Option<&Value>) -> bool {
    HANDED_OVER_STEPS
        .iter()
        .any(|handed_over| step["name"] == *handed_over)
        && next.is_none_or(|next| next["conclusion"] == "skipped")
}

/// The steps of a run's jobs that passed, named by workflow, job, step and the kind of runner.
pub fn timed_steps(workflow: &str, jobs: &Value) -> Vec<Timed> {
    jobs["jobs"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|job| {
            let steps = job["steps"].as_array().map_or(&[][..], Vec::as_slice);

            steps
                .iter()
                .enumerate()
                .filter(|(index, step)| {
                    !waits_on_purpose(step) && !was_handed_over(step, steps.get(index + 1))
                })
                .filter_map(move |(_, step)| {
                    let started = parse_timestamp(step["started_at"].as_str()?)?;
                    let finished = parse_timestamp(step["completed_at"].as_str()?)?;

                    (step["conclusion"] == "success").then(|| Timed {
                        step: format!(
                            "{workflow}: {} / {} ({})",
                            job["name"].as_str().unwrap_or_default(),
                            step["name"].as_str().unwrap_or_default(),
                            runner_kind(job)
                        ),
                        started,
                        seconds: finished - started,
                    })
                })
        })
        .collect()
}

fn median(times: &mut [i64]) -> i64 {
    times.sort_unstable();
    times[times.len() / 2]
}

/// The steps whose median over the day before `now` is far above the week before that, slowest first.
/// A step whose time depends on the change, such as the tests it affects, had slow runs before too.
pub fn slower(steps: &[Timed], now: i64) -> Vec<Slower> {
    let mut times: BTreeMap<&str, (Vec<i64>, Vec<i64>)> = BTreeMap::new();

    for step in steps {
        let (before, today) = times.entry(&step.step).or_default();

        if step.started >= now - DAY {
            today.push(step.seconds);
        } else {
            before.push(step.seconds);
        }
    }

    let mut found: Vec<Slower> = times
        .into_iter()
        .filter(|(_, (before, today))| before.len() >= FEWEST_BEFORE && today.len() >= FEWEST_NOW)
        .filter_map(|(step, (mut before, mut today))| {
            let step = Slower {
                step: step.to_owned(),
                before: median(&mut before),
                now: median(&mut today),
            };
            let was_often_this_slow = step.now <= before[before.len() * 9 / 10];
            let jumped =
                step.now >= step.before * TIMES_SLOWER && step.now >= step.before + SECONDS_SLOWER;

            (jumped && !was_often_this_slow).then_some(step)
        })
        .collect();
    found.sort_by_key(|step| step.before - step.now);

    found
}

/// The issue's text for the slower steps.
pub fn report(found: &[Slower]) -> String {
    let rows: String = found
        .iter()
        .map(|step| {
            format!(
                "| {} | {} s | {} s |\n",
                step.step.replace('|', "\\|"),
                step.before,
                step.now
            )
        })
        .collect();

    format!(
        "The median of the last day against the week before it. This closes by itself once no step stands out.\n\n| Step | Week before | Last day |\n| --- | --- | --- |\n{rows}"
    )
}

fn day_text(seconds: i64) -> String {
    let days = seconds.div_euclid(DAY) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = (shifted_month + 2) % 12 + 1;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let rest = seconds.rem_euclid(DAY);

    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest / 60 % 60,
        rest % 60
    )
}

fn read_steps(github: &GitHub, now: i64) -> Result<Vec<Timed>, String> {
    let mut steps = Vec::new();

    for workflow in WORKFLOWS {
        for day in 0..=WEEK / DAY {
            let until = now - day * DAY;
            let runs = github.get(&format!(
                "actions/workflows/{workflow}/runs?status=success&per_page={RUNS_PER_DAY}&created={}..{}",
                day_text(until - DAY),
                day_text(until)
            ))?;

            for run in runs["workflow_runs"].as_array().into_iter().flatten() {
                let jobs = github.get(&format!(
                    "actions/runs/{}/jobs?per_page=100",
                    run["id"].as_u64().unwrap_or_default()
                ))?;
                steps.extend(timed_steps(workflow, &jobs));
            }
        }
    }

    Ok(steps)
}

fn publish(github: &GitHub, found: &[Slower]) -> Result<(), String> {
    let open = github.get(&format!("issues?state=open&labels={LABEL}&per_page=1"))?;
    let number = open[0]["number"].as_u64();

    match (number, found.is_empty()) {
        (Some(number), true) => github.set_state(number, "closed", "completed"),
        (Some(number), false) => github
            .send(
                "PATCH",
                &format!("issues/{number}"),
                Some(json!({ "body": report(found) })),
            )
            .map(drop),
        (None, false) => github
            .send(
                "POST",
                "issues",
                Some(json!({ "title": TITLE, "body": report(found), "labels": [LABEL] })),
            )
            .map(drop),
        (None, true) => Ok(()),
    }
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let mut now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_secs() as i64;
    let mut dry_run = false;
    let mut rest = arguments.iter();

    while let Some(argument) = rest.next() {
        match argument.as_str() {
            "--dry-run" => dry_run = true,
            "--at" => {
                now = rest
                    .next()
                    .and_then(|time| parse_timestamp(time))
                    .ok_or_else(|| USAGE.to_owned())?;
            }
            _ => return Err(USAGE.to_owned()),
        }
    }

    let github = GitHub::from_environment()?;
    let steps = read_steps(&github, now)?;
    let found = slower(&steps, now);
    println!("{} step times, {} slower", steps.len(), found.len());

    if !found.is_empty() {
        println!("{}", report(&found));
    }

    if dry_run {
        Ok(())
    } else {
        publish(&github, &found)
    }
}
