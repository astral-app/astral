use serde_json::{Value, json};

const GATEWAY_FIRST: u8 = 0;
const PRESS_AFTER: u8 = 1;

struct Step {
    after: u64,
    order: u8,
    request: Value,
}

fn listed<'a>(recording: &'a Value, key: &str) -> &'a [Value] {
    recording
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

fn dispatches(recording: &Value) -> &[Value] {
    recording
        .as_array()
        .map_or_else(|| listed(recording, "dispatches"), Vec::as_slice)
}

fn gateway_steps(recording: &Value) -> impl Iterator<Item = Step> + '_ {
    dispatches(recording)
        .iter()
        .enumerate()
        .filter_map(|(index, dispatch)| {
            let kind = dispatch["type"].as_str()?;
            let after = dispatch["after"].as_u64().unwrap_or_default();
            let message = json!({ "op": 0, "s": index + 1, "t": kind, "d": dispatch["data"] });

            Some(Step {
                after,
                order: GATEWAY_FIRST,
                request: json!({ "after": after, "method": "POST", "route": "/gateway", "body": message }),
            })
        })
}

fn press_steps(recording: &Value) -> impl Iterator<Item = Step> + '_ {
    listed(recording, "presses").iter().filter_map(|press| {
        let identifier = press["identifier"].as_str()?;
        let after = press["after"].as_u64().unwrap_or_default();

        Some(Step {
            after,
            order: PRESS_AFTER,
            request: json!({ "after": after, "method": "POST", "route": "/press", "body": { "identifier": identifier } }),
        })
    })
}

pub fn steps(recording: &Value) -> Vec<Value> {
    let mut steps: Vec<Step> = gateway_steps(recording)
        .chain(press_steps(recording))
        .collect();
    steps.sort_by_key(|step| (step.after, step.order));

    steps.into_iter().map(|step| step.request).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn routes(steps: &[Value]) -> Vec<String> {
        steps
            .iter()
            .map(|step| {
                let body = &step["body"];
                let named = body["t"].as_str().or_else(|| body["identifier"].as_str());
                format!(
                    "{} {}",
                    step["route"].as_str().unwrap_or_default(),
                    named.unwrap_or_default()
                )
            })
            .collect()
    }

    #[test]
    fn a_session_becomes_dev_route_requests_on_one_timeline() {
        let recording = json!({
            "dispatches": [
                { "after": 200, "type": "MESSAGE_CREATE", "data": { "id": "1" } },
                { "after": 0, "type": "TYPING_START", "data": {} },
            ],
            "presses": [
                { "after": 200, "identifier": "message-row" },
                { "after": 50, "identifier": "chat-input" },
                { "after": 60 },
            ],
        });

        assert_eq!(
            routes(&steps(&recording)),
            [
                "/gateway TYPING_START",
                "/press chat-input",
                "/gateway MESSAGE_CREATE",
                "/press message-row",
            ]
        );
    }

    #[test]
    fn a_gateway_fixture_plays_as_numbered_dispatches() {
        let fixture =
            json!([{ "after": 5, "type": "PRESENCE_UPDATE", "data": { "status": "idle" } }]);

        assert_eq!(
            steps(&fixture),
            [json!({
                "after": 5,
                "method": "POST",
                "route": "/gateway",
                "body": { "op": 0, "s": 1, "t": "PRESENCE_UPDATE", "d": { "status": "idle" } },
            })]
        );
        assert!(steps(&json!({ "other": true })).is_empty());
    }
}
