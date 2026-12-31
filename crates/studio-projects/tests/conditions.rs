use astral_studio_projects::answer;
use serde_json::{Value, json};

fn ask(question: Value) -> Value {
    let reply: Value = serde_json::from_str(&answer(&question.to_string())).unwrap();
    assert_eq!(reply.get("error"), None, "{question}");

    reply["value"].clone()
}

fn conditions(changed: Value) -> Value {
    let mut all = json!({
        "network": "online", "held": false, "chaos": null, "busy": false, "push": true, "second": false, "still": false,
        "crowd": null, "roles": null, "theme": "dark", "locale": "en-US", "zone": "UTC",
        "platform": "ios", "shape": "portrait", "scene": "", "api": null,
    });

    for (name, value) in changed.as_object().unwrap() {
        all[name] = value.clone();
    }

    all
}

fn choose(conditions: Value, choice: Value) -> Value {
    ask(json!({ "ask": "phone_choose", "conditions": conditions, "choice": choice }))
}

#[test]
fn a_held_phone_stays_offline_whatever_its_connection_is() {
    let held = choose(
        conditions(json!({ "network": "lte" })),
        json!({ "set": "held", "held": true }),
    );
    assert_eq!(held["acts"][0]["input"]["mode"], json!("offline"));

    let faster = choose(
        held["conditions"].clone(),
        json!({ "set": "network", "network": "online" }),
    );
    assert_eq!(faster["acts"][0]["input"]["mode"], json!("offline"));

    let let_go = choose(
        faster["conditions"].clone(),
        json!({ "set": "held", "held": false }),
    );
    assert_eq!(let_go["acts"][0]["input"]["mode"], json!("online"));
}

#[test]
fn only_what_a_phone_starts_with_restarts_the_phone() {
    for (choice, restarts) in [
        (json!({ "set": "locale", "locale": "ko" }), true),
        (json!({ "set": "locale", "locale": "en-US" }), false),
        (json!({ "set": "zone", "zone": "Asia/Seoul" }), true),
        (json!({ "set": "scene", "scene": "quiet" }), true),
        (json!({ "set": "shape", "shape": "landscape" }), false),
        (json!({ "set": "busy", "on": true }), false),
        (json!({ "set": "push", "on": false }), true),
    ] {
        assert_eq!(
            choose(conditions(json!({})), choice.clone())["restarts"],
            json!(restarts),
            "{choice}"
        );
    }
}

#[test]
fn a_started_phone_hears_only_what_differs_from_the_usual() {
    let start = |changed| ask(json!({ "ask": "phone_start", "conditions": conditions(changed) }));

    let usual = start(json!({}));
    assert_eq!(usual["acts"], json!([]));
    assert_eq!(usual["scene"], Value::Null);
    assert_eq!(usual["device"]["push"], json!(true));

    let changed = start(json!({
        "network": "slow", "busy": true, "second": true, "roles": [], "theme": "light",
        "platform": "android",
    }));
    let told: Vec<&Value> = changed["acts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|act| match &act["input"]["kind"] {
            Value::Null => &act["name"],
            kind => kind,
        })
        .collect();
    assert_eq!(told, ["network", "busy", "account", "phone_view_as"]);
    assert_eq!(changed["device"]["appearance"], json!("light"));
    assert_eq!(changed["device"]["android"], json!(true));
}

#[test]
fn a_dismissed_question_still_answers_the_addon() {
    let answered = |question, answer| {
        ask(json!({ "ask": "phone_answer", "question": question, "answer": answer }))
    };

    assert_eq!(
        answered(
            json!({ "kind": "file", "request": 4, "extensions": [] }),
            Value::Null
        ),
        json!({ "kind": "pickFile", "request": 4, "error": "cancelled" })
    );
    assert_eq!(
        answered(
            json!({ "kind": "date", "request": 5, "spec": {} }),
            Value::Null
        ),
        json!({ "kind": "pickDate", "request": 5 })
    );
    assert_eq!(
        answered(
            json!({ "kind": "text", "request": 6 }),
            json!({ "value": "hi" })
        ),
        json!({ "kind": "editText", "request": 6, "value": "hi" })
    );
    assert_eq!(
        answered(json!({ "kind": "alert" }), Value::Null),
        Value::Null
    );
}
