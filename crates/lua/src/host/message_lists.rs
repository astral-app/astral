use serde_json::Value;

const DEEPEST: usize = 8;

/// Where Discord shows the messages an answer holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Chat,
    Pins,
    Search,
}

/// The place an answer to this request fills, or nothing for one without messages.
pub fn place_of(method: &str, path: &str) -> Option<Place> {
    let route: Vec<&str> = super::http::api_path(path)
        .trim_start_matches('/')
        .split('/')
        .collect();
    let is_get = method == "GET";

    match route.as_slice() {
        ["channels", _, "messages"] if is_get => Some(Place::Chat),
        ["channels", _, "pins"] | ["channels", _, "messages", "pins"] if is_get => {
            Some(Place::Pins)
        }
        ["channels" | "guilds", _, "messages", "search"]
        | ["channels" | "guilds", _, "messages", "search", "tabs"]
        | ["users", "@me", "messages", "search"]
        | ["users", "@me", "messages", "search", "tabs"]
            if is_get || method == "POST" =>
        {
            Some(Place::Search)
        }
        _ => None,
    }
}

fn is_message(value: &Value) -> bool {
    value["author"].is_object() && value["id"].is_string() && value["channel_id"].is_string()
}

/// Visits every message in an answer, however Discord nests them.
pub fn visit(value: &mut Value, seen: &mut impl FnMut(&mut Value)) {
    visit_within(value, DEEPEST, seen);
}

fn visit_within(value: &mut Value, depth: usize, seen: &mut impl FnMut(&mut Value)) {
    if is_message(value) {
        seen(value);
        return;
    }

    let Some(depth) = depth.checked_sub(1) else {
        return;
    };

    match value {
        Value::Array(values) => {
            for value in values {
                visit_within(value, depth, seen);
            }
        }
        Value::Object(fields) => {
            for value in fields.values_mut() {
                visit_within(value, depth, seen);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Place, place_of, visit};

    #[test]
    fn answers_with_messages_are_told_apart() {
        let places = [
            ("GET", "/api/v9/channels/1/messages", Some(Place::Chat)),
            ("POST", "/api/v9/channels/1/messages", None),
            ("GET", "/api/v9/channels/1/messages/2", None),
            ("GET", "/api/v9/channels/1/pins", Some(Place::Pins)),
            ("PUT", "/api/v9/channels/1/messages/pins/2", None),
            ("GET", "/api/v9/channels/1/messages/pins", Some(Place::Pins)),
            (
                "GET",
                "/api/v9/guilds/1/messages/search",
                Some(Place::Search),
            ),
            (
                "POST",
                "/api/v9/guilds/1/messages/search/tabs",
                Some(Place::Search),
            ),
            (
                "POST",
                "/api/v10/users/@me/messages/search/tabs",
                Some(Place::Search),
            ),
            ("GET", "/api/v9/users/@me", None),
        ];

        for (method, path, place) in places {
            assert_eq!(place_of(method, path), place, "{method} {path}");
        }
    }

    #[test]
    fn nested_messages_are_visited_once() {
        let message = |id: &str| {
            json!({
                "id": id, "channel_id": "9", "author": { "id": "8" },
                "referenced_message": { "id": "7", "channel_id": "9", "author": { "id": "8" } },
            })
        };

        for mut answer in [
            json!([message("1"), message("2")]),
            json!({ "items": [{ "message": message("1") }, { "message": message("2") }] }),
            json!({ "messages": [[message("1")], [message("2")]], "total_results": 2 }),
            json!({ "tabs": { "messages": { "messages": [[message("1")], [message("2")]] } } }),
        ] {
            let mut ids = Vec::new();
            visit(&mut answer, &mut |message: &mut Value| {
                ids.push(message["id"].as_str().unwrap_or_default().to_owned());
            });
            assert_eq!(ids, ["1", "2"]);
        }
    }
}
