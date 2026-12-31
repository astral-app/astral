//! Turns what the studio asks of `whizzler astral dev bridge` into the job a paired phone runs itself.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value, json};

/// A request for the phone's development server.
#[derive(Debug, PartialEq, Serialize)]
pub struct Job {
    pub method: &'static str,
    pub route: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub query: Option<BTreeMap<&'static str, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}

fn asked<'a>(query: &'a str, name: &str) -> &'a str {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find_map(|(key, value)| (key == name).then_some(value))
        .unwrap_or("0")
}

fn picked(body: &Map<String, Value>, names: &[&str]) -> Value {
    names
        .iter()
        .filter_map(|name| Some(((*name).to_owned(), body.get(*name)?.clone())))
        .collect::<Map<String, Value>>()
        .into()
}

fn sending(method: &'static str, route: &str, body: &Value) -> Job {
    Job {
        method,
        route: route.to_owned(),
        query: None,
        body: Some(body.to_string()),
    }
}

fn reading(route: &str, query: Option<BTreeMap<&'static str, String>>) -> Job {
    Job {
        method: "GET",
        route: route.to_owned(),
        query,
        body: None,
    }
}

/// The phone's job for a bridge request, or nothing for a path the phone has no answer for.
pub fn job(path: &str, method: &str, body: &str) -> Result<Option<Job>, String> {
    let (route, query) = path.split_once('?').unwrap_or((path, ""));

    let body: Map<String, Value> = if body.is_empty() {
        Map::new()
    } else {
        serde_json::from_str(body)
            .map_err(|error| format!("Failed to read the request for {route}: {error}"))?
    };

    Ok(match (method, route) {
        ("POST", "/push") => {
            let mut plugin = picked(&body, &["manifest", "main", "modules", "assets"]);

            for files in ["modules", "assets"] {
                if plugin[files].is_null() {
                    plugin[files] = json!({});
                }
            }

            Some(sending("PUT", "/plugin", &plugin))
        }
        ("POST", "/eval") => {
            let mut code = picked(&body, &["plugin", "code"]);
            code["shapes"] = json!(true);

            Some(sending("POST", route, &code))
        }
        ("POST", "/at" | "/tap") => Some(sending("POST", route, &picked(&body, &["x", "y"]))),
        ("POST", "/type") => Some(sending("POST", route, &picked(&body, &["text"]))),
        ("POST", "/gateway/record") => {
            let on = body.get("on") == Some(&Value::Bool(true));

            Some(sending("POST", route, &json!({ "on": on })))
        }
        ("POST", "/draft") => Some(sending(
            "POST",
            route,
            &picked(&body, &["files", "wear", "stop"]),
        )),
        ("POST", "/tree") => Some(sending("POST", route, &json!({}))),
        ("GET", "/presses") => {
            let after: i64 = asked(query, "after").parse().unwrap_or(0);

            Some(sending("POST", route, &json!({ "after": after })))
        }
        ("GET", "/logs") => {
            let since = asked(query, "since").to_owned();

            Some(reading(route, Some(BTreeMap::from([("since", since)]))))
        }
        ("GET", "/screenshot" | "/status") => Some(reading(route, None)),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Job, job};

    fn body(job: &Job) -> Value {
        serde_json::from_str(job.body.as_deref().unwrap()).unwrap()
    }

    fn found(path: &str, method: &str, body: &str) -> Job {
        job(path, method, body).unwrap().unwrap()
    }

    #[test]
    fn push_and_eval_take_the_shapes_the_phone_expects() {
        let pushed = found("/push", "POST", r#"{"manifest":"m","main":"x"}"#);
        assert_eq!((pushed.method, pushed.route.as_str()), ("PUT", "/plugin"));
        assert_eq!(
            body(&pushed),
            json!({ "manifest": "m", "main": "x", "modules": {}, "assets": {} })
        );

        let modules = r#"{"manifest":"m","main":"x","modules":{"a.lua":"return 1"}}"#;
        assert_eq!(
            body(&found("/push", "POST", modules))["modules"]["a.lua"],
            "return 1"
        );

        let assets = r#"{"manifest":"m","main":"x","assets":{"a.png":"AQI="}}"#;
        assert_eq!(
            body(&found("/push", "POST", assets))["assets"],
            json!({ "a.png": "AQI=" })
        );
        assert_eq!(
            body(&found(
                "/eval",
                "POST",
                r#"{"plugin":"p","code":"return 1"}"#
            )),
            json!({ "plugin": "p", "code": "return 1", "shapes": true })
        );
    }

    #[test]
    fn touches_and_text_pass_only_what_belongs_to_them() {
        let tapped = found("/tap", "POST", r#"{"x":0.1,"y":0.2,"more":true}"#);
        assert_eq!(body(&tapped), json!({ "x": 0.1, "y": 0.2 }));
        assert_eq!(
            body(&found("/type", "POST", r#"{"text":"hi"}"#)),
            json!({ "text": "hi" })
        );
        assert_eq!(body(&found("/tree", "POST", "{}")), json!({}));
    }

    #[test]
    fn a_draft_reaches_the_phone_with_its_files() {
        let sent = r#"{"files":[{"path":"theme.toml","start":0,"data":"AQI="}],"wear":["theme"]}"#;
        let job = found("/draft", "POST", sent);
        assert_eq!((job.method, job.route.as_str()), ("POST", "/draft"));
        assert_eq!(body(&job), serde_json::from_str::<Value>(sent).unwrap());
    }

    #[test]
    fn logs_presses_and_screenshots_carry_their_query() {
        let logs = found("/logs?since=4", "GET", "");
        assert_eq!(logs.query.unwrap()["since"], "4");
        assert_eq!(
            body(&found("/presses?after=9", "GET", "")),
            json!({ "after": 9 })
        );
        assert_eq!(found("/screenshot", "GET", "").body, None);
        assert_eq!(job("/webtransport", "GET", "").unwrap(), None);
    }

    #[test]
    fn only_a_real_yes_starts_a_recording() {
        assert_eq!(
            body(&found("/gateway/record", "POST", r#"{"on":true}"#)),
            json!({ "on": true })
        );
        assert_eq!(
            body(&found("/gateway/record", "POST", r#"{"on":"yes"}"#)),
            json!({ "on": false })
        );
    }
}
