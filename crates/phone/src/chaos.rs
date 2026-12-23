use astral_world::Dice;
use serde_json::{Value, json};

const ROLL_SIDES: u64 = 1000;
const OFFLINE_BELOW: u64 = 80;
const SERVER_ERROR_BELOW: u64 = 160;
const RATE_LIMITED_BELOW: u64 = 220;
const SERVER_ERROR: i64 = 503;
const RATE_LIMITED: i64 = 429;
const RETRY_AFTER_SECONDS: &str = "2";
const OFFLINE: &str = "The Internet connection appears to be offline.";
const FIRST_EVENT_MS: f64 = 5_000.0;
const SHORTEST_GAP_MS: u64 = 8_000;
const GAP_RANGE_MS: u64 = 12_000;
pub(crate) const SYSTEM_EVENTS: [&str; 7] = [
    "app.memory_warning",
    "app.background",
    "app.foreground",
    "app.screenshot",
    "gateway.invalid_session",
    "gateway.invalid_session.resumable",
    "gateway.reconnect",
];

pub struct Chaos {
    seed: u64,
    dice: Dice,
    next_event_ms: Option<f64>,
}

impl Chaos {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            dice: Dice::new(seed),
            next_event_ms: None,
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn request(&mut self, options: &Value) -> Option<Value> {
        let url = options["url"].as_str().unwrap_or_default();
        let failed = |status: i64, headers: Value, error: Option<&str>| {
            let mut answer = json!({ "status": status, "ok": false, "url": url, "headers": headers, "body": "" });

            if let Some(error) = error {
                answer["error"] = Value::from(error);
            }

            answer
        };

        match self.dice.below(ROLL_SIDES) {
            roll if roll < OFFLINE_BELOW => Some(failed(0, json!({}), Some(OFFLINE))),
            roll if roll < SERVER_ERROR_BELOW => Some(failed(SERVER_ERROR, json!({}), None)),
            roll if roll < RATE_LIMITED_BELOW => Some(failed(
                RATE_LIMITED,
                json!({ "retry-after": RETRY_AFTER_SECONDS }),
                None,
            )),
            _ => None,
        }
    }

    pub fn system_event(&mut self, now_ms: f64) -> Option<&'static str> {
        let due = *self.next_event_ms.get_or_insert(now_ms + FIRST_EVENT_MS);

        if now_ms < due {
            return None;
        }

        let gap = SHORTEST_GAP_MS + self.dice.below(GAP_RANGE_MS);
        self.next_event_ms = Some(now_ms + gap as f64);

        self.dice.pick(&SYSTEM_EVENTS).copied()
    }
}
