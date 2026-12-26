use serde_json::{Value, json};

const TAP_MS: f64 = 40.0;
const DEFAULT_STRENGTH: f64 = 0.7;
const LONGEST_TEXT: f64 = 9_007_199_254_740_991.0;

fn text(effect: &Value, name: &str) -> String {
    match effect.get(name) {
        Some(Value::String(text)) => text.clone(),
        None | Some(Value::Null) => String::new(),
        Some(other) => other.to_string(),
    }
}

fn number(effect: &Value, name: &str) -> f64 {
    effect.get(name).and_then(Value::as_f64).unwrap_or(0.0)
}

fn strength(name: &str) -> f64 {
    match name {
        "selection" | "soft" => 0.3,
        "light" => 0.4,
        "medium" => 0.7,
        "rigid" => 0.9,
        "heavy" | "error" => 1.0,
        "success" | "warning" => 0.8,
        _ => DEFAULT_STRENGTH,
    }
}

fn buzz(events: Vec<Value>) -> Value {
    json!({ "kind": "buzz", "events": events })
}

fn pattern(effect: &Value) -> Value {
    let events = effect
        .get("events")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|event| {
            let duration = number(event, "duration");
            json!({
                "time": event.get("time").and_then(Value::as_f64).unwrap_or(0.0),
                "intensity": event.get("intensity").and_then(Value::as_f64).unwrap_or(1.0),
                "duration": if duration == 0.0 { TAP_MS } else { duration },
            })
        })
        .collect();

    buzz(events)
}

fn note(text: String) -> Value {
    json!({ "kind": "note", "text": text })
}

fn question(question: Value) -> Value {
    json!({ "kind": "question", "question": question })
}

fn strings(effect: &Value, name: &str) -> Vec<String> {
    effect
        .get(name)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|value| text(&json!({ "value": value }), "value"))
        .collect()
}

pub fn present(effect: Value) -> Value {
    let kind = effect
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let request = number(&effect, "request");

    match kind {
        "haptic" => buzz(vec![json!({
            "time": 0.0,
            "intensity": strength(&text(&effect, "strength")),
            "duration": TAP_MS,
        })]),
        "haptics" => pattern(&effect),
        "alert" => {
            let buttons = if effect.get("buttons").is_some_and(Value::is_array) {
                strings(&effect, "buttons")
            } else {
                vec!["OK".to_owned()]
            };
            question(json!({
                "kind": "alert",
                "title": text(&effect, "title"),
                "message": text(&effect, "message"),
                "buttons": buttons,
            }))
        }
        "editText" => {
            let maximum = number(&effect, "maximum");
            question(json!({
                "kind": "text",
                "request": request,
                "title": text(&effect, "title"),
                "value": text(&effect, "value"),
                "maximum": if maximum == 0.0 { LONGEST_TEXT } else { maximum },
            }))
        }
        "pickDate" => {
            question(json!({ "kind": "date", "request": request, "spec": effect["spec"] }))
        }
        "pickFile" => question(json!({
            "kind": "file",
            "request": request,
            "extensions": strings(&effect, "extensions"),
        })),
        "capturePhoto" => question(json!({
            "kind": "camera",
            "request": request,
            "front": effect["front"],
            "maximum": number(&effect, "maximum"),
        })),
        "recordAudio" => question(json!({
            "kind": "recorder",
            "request": request,
            "seconds": number(&effect, "seconds"),
        })),
        "share" => question(json!({
            "kind": "share",
            "text": text(&effect, "text"),
            "name": effect["name"],
            "data": effect["data"],
        })),
        "open" => {
            let url = text(&effect, "url");
            let app = effect["app"].as_str();
            let is_web = url.starts_with("https://") || url.starts_with("http://");
            let line = match app {
                Some(app) => format!("Opened {url} in {app}"),
                None if effect["missing"] == true => format!("No app on this phone opens {url}"),
                None => format!("Opened {url}"),
            };
            json!({ "kind": "open", "url": url, "web": is_web && app.is_none(), "note": line })
        }
        "unsupported" => {
            let name = text(&effect, "name");
            json!({ "kind": "note", "text": format!("Not simulated: {name}"), "doubted": name })
        }
        "unsimulated" => note(format!("Not simulated: {}", text(&effect, "name"))),
        "simulated" => note(text(&effect, "line")),
        "offline" => note(format!(
            "Offline: {} {} was not sent",
            text(&effect, "method"),
            text(&effect, "path")
        )),
        _ => effect,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_named_haptic_becomes_one_tap_at_its_strength() {
        assert_eq!(
            present(json!({ "kind": "haptic", "strength": "rigid" })),
            json!({ "kind": "buzz", "events": [{ "time": 0.0, "intensity": 0.9, "duration": 40.0 }] })
        );
    }

    #[test]
    fn a_pattern_fills_in_missing_intensity_and_duration() {
        assert_eq!(
            present(json!({ "kind": "haptics", "events": [{ "time": 50 }] })),
            json!({ "kind": "buzz", "events": [{ "time": 50.0, "intensity": 1.0, "duration": 40.0 }] })
        );
    }

    #[test]
    fn an_unsupported_call_is_noted_and_doubted() {
        assert_eq!(
            present(json!({ "kind": "unsupported", "name": "astral.ai" })),
            json!({ "kind": "note", "text": "Not simulated: astral.ai", "doubted": "astral.ai" })
        );
    }

    #[test]
    fn an_alert_without_buttons_offers_ok() {
        assert_eq!(
            present(json!({ "kind": "alert", "title": "Hi" })),
            json!({ "kind": "question", "question": {
                "kind": "alert", "title": "Hi", "message": "", "buttons": ["OK"],
            } })
        );
    }

    #[test]
    fn only_web_links_open_in_the_browser() {
        assert_eq!(
            present(json!({ "kind": "open", "url": "discord://x" }))["web"],
            false
        );
        assert_eq!(
            present(json!({ "kind": "open", "url": "https://astral.llc" }))["web"],
            true
        );
    }

    #[test]
    fn a_link_opens_in_the_app_that_takes_it() {
        let link = "https://open.spotify.com/track/1";
        let opened = present(json!({ "kind": "open", "url": link, "app": "Spotify" }));
        assert_eq!(opened["web"], false);
        assert_eq!(opened["note"], format!("Opened {link} in Spotify"));
        assert_eq!(
            present(json!({ "kind": "open", "url": "tidal://", "missing": true }))["note"],
            "No app on this phone opens tidal://"
        );
    }

    #[test]
    fn other_effects_pass_through() {
        let effect = json!({ "kind": "sound", "path": "/a.mp3" });
        assert_eq!(present(effect.clone()), effect);
    }
}
