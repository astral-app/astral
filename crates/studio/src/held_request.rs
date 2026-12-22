use serde_json::Value;

#[derive(Debug, PartialEq)]
pub enum Held {
    Answered(Value),
    Unsent,
    Sent,
}

pub fn claim(
    queued: &mut Vec<Value>,
    replayed: &mut Vec<(u64, Value)>,
    request: u64,
    options: &Value,
) -> Held {
    if let Some(at) = replayed
        .iter()
        .position(|(answered, _)| *answered == request)
    {
        return Held::Answered(replayed.remove(at).1);
    }

    let waiting = queued
        .iter()
        .position(|effect| effect["kind"] == "http" && effect["request"] == request);

    if let Some(at) = waiting {
        queued.remove(at);
        return Held::Unsent;
    }

    if repeatable(options) {
        Held::Unsent
    } else {
        Held::Sent
    }
}

fn repeatable(options: &Value) -> bool {
    options["method"].as_str().is_none_or(|method| {
        method.eq_ignore_ascii_case("GET") || method.eq_ignore_ascii_case("HEAD")
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_queued_post_leaves_the_queue_when_it_is_claimed() {
        let post = json!({ "method": "POST" });
        let mut queued = vec![
            json!({ "kind": "http", "request": 1, "options": post }),
            json!({ "kind": "http", "request": 2, "options": post }),
            json!({ "kind": "cancelHttp", "request": 1 }),
        ];

        assert_eq!(claim(&mut queued, &mut Vec::new(), 1, &post), Held::Unsent);
        assert_eq!(queued.len(), 2);
        assert_eq!(queued[0]["request"], 2);
        assert_eq!(claim(&mut queued, &mut Vec::new(), 1, &post), Held::Sent);
    }

    #[test]
    fn a_get_that_already_left_can_be_repeated() {
        for options in [
            json!({}),
            json!({ "method": "get" }),
            json!({ "method": "HEAD" }),
        ] {
            assert_eq!(
                claim(&mut Vec::new(), &mut Vec::new(), 1, &options),
                Held::Unsent
            );
        }
    }

    #[test]
    fn a_recorded_answer_is_used_once() {
        let post = json!({ "method": "POST" });
        let mut replayed = vec![(7, json!({ "status": 200 }))];

        assert_eq!(
            claim(&mut Vec::new(), &mut replayed, 7, &post),
            Held::Answered(json!({ "status": 200 }))
        );
        assert!(replayed.is_empty());
    }
}
