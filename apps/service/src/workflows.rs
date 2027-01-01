use crate::linked_roles::console_error;
use astral_github_app::{GitHub, REPOSITORY, has_key};
use serde_json::json;
use worker::{Env, Request, Response, Result, RouteContext, Router};

const TIMER_CACHE_SECONDS: u64 = 600;
const BRANCH: &str = "main";
const QUARTER_HOUR_MS: i64 = 900_000;
const QUARTERS_AN_HOUR: i64 = 4;
const QUARTERS_IN_SIX_HOURS: i64 = 24;

struct Timed {
    workflow: &'static str,
    every: i64,
    at: i64,
}

const TIMED: [Timed; 4] = [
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

async fn start(github: &GitHub, workflow: &str) -> Result<()> {
    let path = format!("/repos/{REPOSITORY}/actions/workflows/{workflow}/dispatches");
    github.post(&path, &json!({ "ref": BRANCH })).await?;

    Ok(())
}

pub async fn start_due(env: &Env, scheduled_ms: i64) {
    let github = match GitHub::sign_in(env).await {
        Ok(github) => github,
        Err(error) => {
            console_error(&format!("Failed to start the timed workflows: {error}"));
            return;
        }
    };

    for workflow in due(scheduled_ms) {
        if let Err(error) = start(&github, workflow).await {
            console_error(&format!("Failed to start {workflow}: {error}"));
        }
    }
}

/// Says whether the timer can start workflows, for the nightly run that looks after it.
async fn timer(_request: Request, context: RouteContext<()>) -> Result<Response> {
    crate::edge_cache::shared("workflow-timer", TIMER_CACHE_SECONDS, async || {
        let works = match GitHub::sign_in(&context.env).await {
            Ok(_) => true,
            Err(error) => {
                console_error(&format!("The timed workflows can't start: {error}"));
                false
            }
        };

        Ok(json!({ "works": works, "key": has_key(&context.env) }).to_string())
    })
    .await
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router.get_async("/v1/workflows/timer", timer)
}
