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
const SYSTEM_EVENTS: [&str; 7] = [
    "app.memory_warning",
    "app.background",
    "app.foreground",
    "app.screenshot",
    "gateway.invalid_session",
    "gateway.invalid_session.resumable",
    "gateway.reconnect",
];
const XORSHIFT_LEFT: u32 = 13;
const XORSHIFT_RIGHT: u32 = 7;
const XORSHIFT_LAST: u32 = 17;
const NONZERO_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

pub struct Chaos {
    seed: u64,
    state: u64,
    next_event_ms: Option<f64>,
}

impl Chaos {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            state: seed ^ NONZERO_SEED,
            next_event_ms: None,
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    fn next(&mut self) -> u64 {
        self.state ^= self.state << XORSHIFT_LEFT;
        self.state ^= self.state >> XORSHIFT_RIGHT;
        self.state ^= self.state << XORSHIFT_LAST;
        self.state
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

        match self.next() % ROLL_SIDES {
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

        let gap = SHORTEST_GAP_MS + self.next() % GAP_RANGE_MS;
        self.next_event_ms = Some(now_ms + gap as f64);
        let index = (self.next() % SYSTEM_EVENTS.len() as u64) as usize;

        SYSTEM_EVENTS.get(index).copied()
    }
}
