use serde::{Deserialize, Serialize};
use worker::{
    Date, DurableObject, Env, Method, Request, RequestInit, Response, Result, RouteContext, Router,
    State, durable_object,
};

use crate::api::{error, now_ms, ok};
use crate::github_identity::verified;

const ROUTE: &str = "/v1/runners";
const BINDING: &str = "RUNNERS";
const DESK: &str = "desk";
const JOB_LIMIT: usize = 100;
pub const STARTING_MS: u64 = 90_000;
pub const WAITING_MS: u64 = 60_000;

/// What a workflow sees of the homelab's runners and which of its jobs wants one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wish {
    pub job: String,
    pub online: usize,
    pub busy: usize,
}

/// One job of one workflow run, asking for a runner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asking {
    pub run: String,
    pub main: bool,
    pub wish: Wish,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Place {
    run: String,
    job: String,
    main: bool,
    since: u64,
    seen: u64,
}

impl Place {
    fn is_for(&self, asking: &Asking) -> bool {
        self.run == asking.run && self.job == asking.wish.job
    }
}

/// Whether the job may use the homelab now, and how many go first when it may not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub granted: bool,
    pub ahead: usize,
}

/// Who waits for the homelab, and whose job is about to start there.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Desk {
    starting: Vec<Place>,
    waiting: Vec<Place>,
}

impl Desk {
    /// Gives a job a runner when one is idle and nobody more urgent waits. Main's jobs go first.
    pub fn ask(&mut self, asking: &Asking, now: u64) -> Turn {
        self.starting
            .retain(|place| now.saturating_sub(place.since) < STARTING_MS);
        self.waiting
            .retain(|place| now.saturating_sub(place.seen) < WAITING_MS);

        if self.starting.iter().any(|place| place.is_for(asking)) {
            return Turn {
                granted: true,
                ahead: 0,
            };
        }

        let index = self
            .waiting
            .iter()
            .position(|place| place.is_for(asking))
            .unwrap_or_else(|| {
                self.waiting.push(Place {
                    run: asking.run.clone(),
                    job: asking.wish.job.clone(),
                    main: asking.main,
                    since: now,
                    seen: now,
                });
                self.waiting.len() - 1
            });
        self.waiting[index].seen = now;
        let mine = self.waiting[index].clone();
        let ahead = self
            .waiting
            .iter()
            .filter(|place| (!place.main, place.since) < (!mine.main, mine.since))
            .count();
        let idle = asking
            .wish
            .online
            .saturating_sub(asking.wish.busy)
            .min(asking.wish.online.saturating_sub(self.starting.len()));

        if ahead >= idle {
            return Turn {
                granted: false,
                ahead,
            };
        }

        self.waiting.remove(index);
        self.starting.push(Place { since: now, ..mine });

        Turn {
            granted: true,
            ahead: 0,
        }
    }
}

/// The one queue for the homelab's runners.
#[durable_object]
pub struct Runners {
    state: State,
}

impl DurableObject for Runners {
    fn new(state: State, _env: Env) -> Self {
        Self { state }
    }

    async fn fetch(&self, mut request: Request) -> Result<Response> {
        let asking: Asking = request.json().await?;
        let storage = self.state.storage();
        let mut desk: Desk = storage.get(DESK).await?.unwrap_or_default();
        let turn = desk.ask(&asking, Date::now().as_millis());
        storage.put(DESK, &desk).await?;

        ok(&turn)
    }
}

async fn ask(mut request: Request, context: RouteContext<()>) -> Result<Response> {
    let claims = verified(&request)
        .await?
        .filter(|claims| claims.is_ours(now_ms() / 1000));

    let Some(claims) = claims else {
        return error(
            "not_allowed",
            "Only astral's workflows ask for runners.",
            403,
        );
    };

    let wish = request.json::<Wish>().await.ok();

    let Some(wish) = wish.filter(|wish| wish.job.len() <= JOB_LIMIT) else {
        return error(
            "invalid_request",
            "That is not a request for a runner.",
            400,
        );
    };

    let asking = Asking {
        run: format!("{}-{}", claims.run_id, claims.run_attempt),
        main: claims.on_main(),
        wish,
    };
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_body(Some(serde_json::to_string(&asking)?.into()));

    context
        .env
        .durable_object(BINDING)?
        .id_from_name("homelab")?
        .get_stub()?
        .fetch_with_request(Request::new_with_init("https://runners/", &init)?)
        .await
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router.post_async(ROUTE, ask)
}
