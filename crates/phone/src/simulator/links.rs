use serde_json::{Value, json};

use super::Simulator;

/// Requests with this number or a later one are the simulated Discord's own, not an addon's.
const DISCORDS_OWN: u64 = 1 << 40;

const LONGEST_LOOKUP_MS: u64 = 10_000;

impl Simulator {
    pub(super) fn look_up_links(&mut self) {
        if self.connection.is_offline() {
            return;
        }

        for lookup in self.server.take_lookups() {
            self.effects.push(json!({
                "kind": "http",
                "request": DISCORDS_OWN + lookup.id,
                "options": { "url": lookup.url, "timeout_ms": LONGEST_LOOKUP_MS },
            }));
        }
    }

    /// Takes what a link the simulated Discord looked up answered. Other answers are left alone.
    pub fn takes_lookup(&mut self, answer: &Value) -> bool {
        let Some(id) = answer["request"]
            .as_u64()
            .filter(|_| answer["kind"] == "http")
            .and_then(|request| request.checked_sub(DISCORDS_OWN))
        else {
            return false;
        };

        self.server.look_up_answered(id, &answer["response"]);

        true
    }
}
