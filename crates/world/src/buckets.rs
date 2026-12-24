use std::hash::{DefaultHasher, Hash, Hasher};

use serde_json::{Map, Value, json};

use crate::state::World;

const REQUESTS_PER_SECOND: usize = 50;
const SECOND_MS: i64 = 1000;
const ANY: &str = "*";

struct RouteLimit {
    method: &'static str,
    shape: &'static [&'static str],
    limit: usize,
    window_ms: i64,
}

const ROUTE_LIMITS: [RouteLimit; 6] = [
    RouteLimit {
        method: "POST",
        shape: &["channels", ANY, "messages"],
        limit: 5,
        window_ms: 5000,
    },
    RouteLimit {
        method: "PUT",
        shape: &["channels", ANY, "messages", ANY, "reactions", ANY, "@me"],
        limit: 1,
        window_ms: 250,
    },
    RouteLimit {
        method: "DELETE",
        shape: &["channels", ANY, "messages", ANY, "reactions", ANY, "@me"],
        limit: 1,
        window_ms: 250,
    },
    RouteLimit {
        method: "PATCH",
        shape: &["channels", ANY, "messages", ANY],
        limit: 5,
        window_ms: 5000,
    },
    RouteLimit {
        method: "POST",
        shape: &["channels", ANY, "typing"],
        limit: 5,
        window_ms: 5000,
    },
    RouteLimit {
        method: "PATCH",
        shape: &["users", "@me"],
        limit: 2,
        window_ms: 3_600_000,
    },
];

#[derive(Clone, Debug)]
pub(crate) struct Bucket {
    opened_ms: i64,
    used: usize,
}

pub(crate) struct Allowance {
    name: String,
    limit: usize,
    remaining: usize,
    reset_ms: i64,
    pub wait_ms: i64,
    pub refused: bool,
}

impl RouteLimit {
    fn fits(&self, method: &str, path: &[&str]) -> bool {
        self.method == method
            && self.shape.len() == path.len()
            && self
                .shape
                .iter()
                .zip(path)
                .all(|(wanted, part)| *wanted == ANY || wanted == part)
    }

    fn name(&self) -> String {
        let mut hasher = DefaultHasher::new();
        (self.method, self.shape).hash(&mut hasher);

        format!("{:016x}", hasher.finish())
    }
}

impl Allowance {
    pub fn write(&self, headers: &mut Map<String, Value>) {
        for (name, value) in [
            ("limit", self.limit.to_string()),
            ("remaining", self.remaining.to_string()),
            ("reset", seconds(self.reset_ms)),
            ("reset-after", seconds(self.wait_ms)),
            ("bucket", self.name.clone()),
        ] {
            headers.insert(format!("x-ratelimit-{name}"), json!(value));
        }
    }
}

fn seconds(ms: i64) -> String {
    format!("{:.3}", ms as f64 / SECOND_MS as f64)
}

impl World {
    pub(crate) fn spend(&mut self, method: &str, path: &[&str]) -> Option<Allowance> {
        let rule = ROUTE_LIMITS.iter().find(|rule| rule.fits(method, path))?;
        let name = rule.name();

        let major = match path {
            ["channels", channel, ..] => *channel,
            _ => "",
        };

        let now = self.now_ms;
        let bucket = self
            .buckets
            .entry(format!("{name}:{major}"))
            .or_insert(Bucket {
                opened_ms: now,
                used: 0,
            });

        if now - bucket.opened_ms >= rule.window_ms {
            *bucket = Bucket {
                opened_ms: now,
                used: 0,
            };
        }

        let refused = bucket.used >= rule.limit;
        bucket.used += usize::from(!refused);
        let reset_ms = bucket.opened_ms + rule.window_ms;

        Some(Allowance {
            name,
            limit: rule.limit,
            remaining: rule.limit - bucket.used,
            reset_ms,
            wait_ms: reset_ms - now,
            refused,
        })
    }

    pub(crate) fn too_many_requests(&mut self) -> Option<i64> {
        let now = self.now_ms;
        self.asked_at.retain(|at| now - at < SECOND_MS);

        if self.asked_at.len() >= REQUESTS_PER_SECOND {
            return Some(self.asked_at[0] + SECOND_MS - now);
        }

        self.asked_at.push(now);

        None
    }
}
