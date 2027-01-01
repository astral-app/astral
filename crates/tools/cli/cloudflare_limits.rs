use serde_json::{Value, json};

use crate::issues::{GitHub, parse_timestamp};
use crate::worker;

const USAGE: &str = "usage: astral worker limits [--from <percent>] [--at <time>] [--dry-run]";
const ACCOUNT: &str = "c0cf01be76d8a95ddd959cbe5d880869";
const TITLE: &str = "Cloudflare: close to a limit";
const LABEL: &str = "cloudflare-limit";
const WARN_FROM: u64 = 70;

const QUERY: &str = r"query($account: String!, $day: Date!, $month: Date!) {
  viewer { accounts(filter: { accountTag: $account }) {
    requests: workersInvocationsAdaptive(limit: 1, filter: { date: $day }) { sum { requests } }
    database: d1AnalyticsAdaptiveGroups(limit: 1, filter: { date: $day }) { sum { rowsRead rowsWritten } }
    keys: kvOperationsAdaptiveGroups(limit: 10, filter: { date: $day }) { dimensions { actionType } sum { requests } }
    objects: durableObjectsInvocationsAdaptiveGroups(limit: 1, filter: { date: $day }) { sum { requests } }
    awake: durableObjectsPeriodicGroups(limit: 1, filter: { date: $day }) { sum { rowsRead rowsWritten duration } }
    files: r2OperationsAdaptiveGroups(limit: 50, filter: { date_geq: $month, date_leq: $day }) { dimensions { actionType } sum { requests } }
  } }
}";

const READS_OF_FILES: [&str; 3] = ["GetObject", "HeadObject", "HeadBucket"];
const FREE_FOR_FILES: [&str; 2] = ["DeleteObject", "AbortMultipartUpload"];

/// The bot's connection to Discord keeps one object awake all day, which alone takes 85% of this limit.
const ALWAYS_AWAKE_FROM: u64 = 95;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limit {
    pub name: &'static str,
    pub used: u64,
    pub most: u64,
    /// The percentage to warn from, where the usual one says nothing.
    from: Option<u64>,
}

impl Limit {
    pub fn percent(&self) -> u64 {
        self.used * 100 / self.most
    }

    fn is_close(&self, from: u64) -> bool {
        self.percent() >= self.from.map_or(from, |own| own.max(from))
    }
}

fn sum(groups: &Value, field: &str, counts: impl Fn(&str) -> bool) -> u64 {
    groups
        .as_array()
        .into_iter()
        .flatten()
        .filter(|group| {
            counts(
                group["dimensions"]["actionType"]
                    .as_str()
                    .unwrap_or_default(),
            )
        })
        .filter_map(|group| group["sum"][field].as_f64())
        .sum::<f64>() as u64
}

/// Everything the free plan limits, from Cloudflare's answer to [`QUERY`].
pub fn limits(account: &Value) -> Vec<Limit> {
    let all = |_: &str| true;
    let limit = |name, used, most| Limit {
        name,
        used,
        most,
        from: None,
    };
    let keys = |action: &'static str| sum(&account["keys"], "requests", |own| own == action);
    let files = &account["files"];

    vec![
        limit(
            "Worker requests today",
            sum(&account["requests"], "requests", all),
            100_000,
        ),
        limit(
            "Database rows read today",
            sum(&account["database"], "rowsRead", all),
            5_000_000,
        ),
        limit(
            "Database rows written today",
            sum(&account["database"], "rowsWritten", all),
            100_000,
        ),
        limit("KV reads today", keys("read"), 100_000),
        limit("KV writes today", keys("write"), 1000),
        limit("KV deletes today", keys("delete"), 1000),
        limit("KV lists today", keys("list"), 1000),
        limit(
            "Durable Object requests today",
            sum(&account["objects"], "requests", all),
            100_000,
        ),
        limit(
            "Durable Object rows read today",
            sum(&account["awake"], "rowsRead", all),
            5_000_000,
        ),
        limit(
            "Durable Object rows written today",
            sum(&account["awake"], "rowsWritten", all),
            100_000,
        ),
        Limit {
            from: Some(ALWAYS_AWAKE_FROM),
            ..limit(
                "Durable Object GB-seconds today",
                sum(&account["awake"], "duration", all),
                13_000,
            )
        },
        limit(
            "R2 writes and lists this month",
            sum(files, "requests", |action| {
                !READS_OF_FILES.contains(&action) && !FREE_FOR_FILES.contains(&action)
            }),
            1_000_000,
        ),
        limit(
            "R2 reads this month",
            sum(files, "requests", |action| READS_OF_FILES.contains(&action)),
            10_000_000,
        ),
    ]
}

/// The issue's text, or nothing when no limit is close.
pub fn report(limits: &[Limit], from: u64) -> Option<String> {
    let close: Vec<String> = limits
        .iter()
        .filter(|limit| limit.is_close(from))
        .map(|limit| {
            format!(
                "| {} | {} | {} | {}% |",
                limit.name,
                limit.used,
                limit.most,
                limit.percent()
            )
        })
        .collect();

    (!close.is_empty()).then(|| {
        format!(
            "astral's servers are close to what Cloudflare's free plan allows. Past a daily limit they stop answering until midnight UTC.\n\n| What | Used | Limit | Share |\n| --- | ---: | ---: | ---: |\n{}\n\nThis issue is updated every few hours and closes itself once nothing is close any more.",
            close.join("\n")
        )
    })
}

fn date(seconds: i64) -> String {
    crate::step_times::day_text(seconds)[..10].to_owned()
}

fn read(now: i64) -> Result<Vec<Limit>, String> {
    let day = date(now);
    let month = format!("{}-01", &day[..7]);
    let answer = worker::graphql(&json!({
        "query": QUERY,
        "variables": { "account": ACCOUNT, "day": day, "month": month },
    }))?;
    let account = &answer["data"]["viewer"]["accounts"][0];

    if account.is_null() {
        return Err(format!("Cloudflare told no usage: {}", answer["errors"]));
    }

    Ok(limits(account))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let mut from = WARN_FROM;
    let mut dry_run = false;
    let mut now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_secs() as i64;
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
            "--from" => {
                from = rest
                    .next()
                    .and_then(|percent| percent.parse().ok())
                    .ok_or_else(|| USAGE.to_owned())?;
            }
            _ => return Err(USAGE.to_owned()),
        }
    }

    let found = read(now)?;

    for limit in &found {
        println!(
            "{:>3}%  {}: {} of {}",
            limit.percent(),
            limit.name,
            limit.used,
            limit.most
        );
    }

    let text = report(&found, from);

    if dry_run {
        if let Some(text) = text {
            println!("\n{text}");
        }

        return Ok(());
    }

    GitHub::from_environment()?.keep_one_issue(LABEL, TITLE, text.as_deref())
}
