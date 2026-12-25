use crate::linked_roles::{REPOSITORY, bearer, console_error};
use serde_json::json;
use worker::{Env, Fetch, Method, Request, RequestInit, Result};

const TOKEN: &str = "GITHUB_WORKFLOWS_TOKEN";
const BRANCH: &str = "main";
const QUARTER_HOUR_MS: i64 = 900_000;
const QUARTERS_AN_HOUR: i64 = 4;
const QUARTERS_IN_SIX_HOURS: i64 = 24;

struct Timed {
    workflow: &'static str,
    every: i64,
    at: i64,
}

const TIMED: [Timed; 5] = [
    Timed {
        workflow: "crash-issues.yml",
        every: 1,
        at: 0,
    },
    Timed {
        workflow: "dependabot-merge.yml",
        every: 1,
        at: 0,
    },
    Timed {
        workflow: "discord-pin.yml",
        every: QUARTERS_AN_HOUR,
        at: 1,
    },
    Timed {
        workflow: "beta.yml",
        every: QUARTERS_AN_HOUR,
        at: 2,
    },
    Timed {
        workflow: "discord-compat.yml",
        every: QUARTERS_IN_SIX_HOURS,
        at: 3,
    },
];

pub fn due(scheduled_ms: i64) -> impl Iterator<Item = &'static str> {
    let quarter = scheduled_ms.div_euclid(QUARTER_HOUR_MS);

    TIMED
        .iter()
        .filter(move |timed| quarter.rem_euclid(timed.every) == timed.at)
        .map(|timed| timed.workflow)
}

async fn start(token: &str, workflow: &str) -> Result<()> {
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(bearer(token, "Bearer")?)
        .with_body(Some(json!({ "ref": BRANCH }).to_string().into()));
    let url = format!(
        "https://api.github.com/repos/{REPOSITORY}/actions/workflows/{workflow}/dispatches"
    );
    let mut response = Fetch::Request(Request::new_with_init(&url, &init)?)
        .send()
        .await?;

    if (200..300).contains(&response.status_code()) {
        return Ok(());
    }

    let detail = response.text().await.unwrap_or_default();
    Err(format!("GitHub answered {}: {detail}", response.status_code()).into())
}

pub async fn start_due(env: &Env, scheduled_ms: i64) {
    let Ok(token) = env.secret(TOKEN).map(|token| token.to_string()) else {
        return;
    };

    for workflow in due(scheduled_ms) {
        if let Err(error) = start(&token, workflow).await {
            console_error(&format!("Failed to start {workflow}: {error}"));
        }
    }
}
