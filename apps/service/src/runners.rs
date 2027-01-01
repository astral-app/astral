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
    /// How long the job usually takes on the homelab, or 0 when nobody measured it.
    #[serde(default)]
    pub takes_ms: u64,
    /// How much sooner it usually ends there than on GitHub's machines, which is how long waiting can pay off.
    #[serde(default)]
    pub saves_ms: Option<u64>,
    /// Whether the job only wants the time nobody else needs.
    #[serde(default)]
    pub spare: bool,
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
    #[serde(default)]
    takes: u64,
    #[serde(default)]
    spare: bool,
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
    /// Whether the job ends sooner on GitHub's machines, so asking again is no use.
    #[serde(default)]
    pub too_long: bool,
}

/// What a job that only uses spare time looks at, to make room in time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Waiting {
    pub waiting: usize,
}

/// Who waits for the homelab, and whose job is about to start there.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Desk {
    starting: Vec<Place>,
    waiting: Vec<Place>,
    #[serde(default)]
    running: Vec<Place>,
}

impl Place {
    /// Who goes first: main, then everybody else, then the jobs for spare time.
    fn order(&self) -> (bool, bool, u64) {
        (self.spare, !self.main, self.since)
    }

    fn ends(&self) -> u64 {
        self.since + self.takes
    }
}

impl Desk {
    /// Forgets the jobs that must have ended, because fewer runners are busy than jobs were sent there.
    fn forget_ended(&mut self, busy: usize, now: u64) {
        self.running.sort_by_key(Place::ends);

        while self.running.len() > busy.max(self.starting.len()) {
            let ended = self
                .running
                .iter()
                .position(|place| now.saturating_sub(place.since) >= STARTING_MS);

            let Some(ended) = ended else { break };
            self.running.remove(ended);
        }
    }

    /// When a runner is free for a job with `ahead` others before it, if every busy one runs a job of known length.
    fn free_at(&self, wish: &Wish, ahead: &[u64], now: u64) -> Option<u64> {
        let is_known = self.running.len() >= wish.busy.min(wish.online)
            && self.running.iter().all(|place| place.takes > 0)
            && ahead.iter().all(|takes| *takes > 0);

        if !is_known || wish.online == 0 {
            return None;
        }

        let mut free: Vec<u64> = self
            .running
            .iter()
            .map(|place| place.ends().max(now))
            .collect();
        free.resize(free.len().max(wish.online), now);

        for takes in ahead {
            free.sort_unstable();
            free[0] += takes;
        }

        free.into_iter().min()
    }

    /// How many jobs wait for a runner now, other than those for spare time.
    pub fn waiting(&self, now: u64) -> usize {
        self.waiting
            .iter()
            .filter(|place| !place.spare && now.saturating_sub(place.seen) < WAITING_MS)
            .count()
    }

    /// Gives a job a runner when one is idle and nobody more urgent waits. Main's jobs go first.
    pub fn ask(&mut self, asking: &Asking, now: u64) -> Turn {
        self.starting
            .retain(|place| now.saturating_sub(place.since) < STARTING_MS);
        self.waiting
            .retain(|place| now.saturating_sub(place.seen) < WAITING_MS);
        self.forget_ended(asking.wish.busy, now);

        if self.starting.iter().any(|place| place.is_for(asking)) {
            return Turn {
                granted: true,
                ahead: 0,
                too_long: false,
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
                    takes: asking.wish.takes_ms,
                    spare: asking.wish.spare,
                });
                self.waiting.len() - 1
            });
        self.waiting[index].seen = now;
        let mine = self.waiting[index].clone();
        let before: Vec<u64> = self
            .waiting
            .iter()
            .filter(|place| place.order() < mine.order())
            .map(|place| place.takes)
            .collect();
        let ahead = before.len();
        let idle = asking
            .wish
            .online
            .saturating_sub(asking.wish.busy)
            .min(asking.wish.online.saturating_sub(self.starting.len()));

        if ahead >= idle {
            let too_long = asking.wish.saves_ms.is_some_and(|saves| {
                self.free_at(&asking.wish, &before, now)
                    .is_some_and(|free| free.saturating_sub(mine.since) > saves)
            });

            if too_long {
                self.waiting.remove(index);
            }

            return Turn {
                granted: false,
                ahead,
                too_long,
            };
        }

        self.waiting.remove(index);
        self.starting.push(Place {
            since: now,
            ..mine.clone()
        });
        self.running.push(Place { since: now, ..mine });

        Turn {
            granted: true,
            ahead: 0,
            too_long: false,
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
        let storage = self.state.storage();
        let mut desk: Desk = storage.get(DESK).await?.unwrap_or_default();

        if request.method() == Method::Get {
            return ok(&Waiting {
                waiting: desk.waiting(Date::now().as_millis()),
            });
        }

        let asking: Asking = request.json().await?;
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

async fn waiting(_request: Request, context: RouteContext<()>) -> Result<Response> {
    context
        .env
        .durable_object(BINDING)?
        .id_from_name("homelab")?
        .get_stub()?
        .fetch_with_str("https://runners/")
        .await
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router.post_async(ROUTE, ask).get_async(ROUTE, waiting)
}
