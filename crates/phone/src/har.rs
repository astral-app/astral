use std::collections::{HashMap, VecDeque};

use astral_core::lua::host::api::gateway_timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::scenario::Heard;
use crate::web_answers::WebReply;

const KEPT_ENTRIES: usize = 500;
const HAR_VERSION: &str = "1.2";
const HTTP_VERSION: &str = "HTTP/2";
const BASE64: &str = "base64";
const UNKNOWN_SIZE: i64 = -1;
const OK_STATUSES: std::ops::Range<i64> = 200..300;

struct Started {
    at_ms: i64,
    options: Value,
}

/// An answer the author wrote, given to every request for its address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptAnswer {
    pub method: String,
    pub url: String,
    pub status: i64,
    pub body: String,
}

/// One request in the list of traffic.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Exchange {
    pub id: u64,
    pub method: String,
    pub url: String,
    pub status: i64,
    /// Why no answer came.
    pub error: Option<String>,
    /// How long it took, in milliseconds.
    pub took: i64,
    /// Whether its answer is text, which can be edited.
    pub is_text: bool,
}

#[derive(Default)]
pub struct Har {
    started: HashMap<u64, Started>,
    entries: VecDeque<Value>,
    replay: HashMap<(String, String), VecDeque<Value>>,
    kept: HashMap<(String, String), Value>,
    last_id: u64,
}

fn method_of(options: &Value) -> String {
    options["method"]
        .as_str()
        .unwrap_or("GET")
        .to_ascii_uppercase()
}

fn url_of(options: &Value) -> String {
    options["url"].as_str().unwrap_or_default().to_owned()
}

fn header_list(headers: &Value) -> Vec<Value> {
    headers
        .as_object()
        .map(|headers| {
            headers
                .iter()
                .map(|(name, value)| json!({ "name": name, "value": value.as_str().unwrap_or_default() }))
                .collect()
        })
        .unwrap_or_default()
}

fn header_map(headers: &Value) -> Value {
    let pairs = headers.as_array().map(Vec::as_slice).unwrap_or_default();
    let map: Map<String, Value> = pairs
        .iter()
        .filter_map(|pair| {
            Some((
                pair["name"].as_str()?.to_ascii_lowercase(),
                Value::from(pair["value"].as_str()?),
            ))
        })
        .collect();

    Value::Object(map)
}

fn content_type(headers: &Value) -> String {
    headers
        .as_object()
        .and_then(|headers| {
            headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
        })
        .and_then(|(_, value)| value.as_str())
        .unwrap_or_default()
        .to_owned()
}

fn body_of(message: &Value) -> (String, Option<&'static str>) {
    match message["body_base64"].as_str() {
        Some(encoded) => (encoded.to_owned(), Some(BASE64)),
        None => (
            message["body"].as_str().unwrap_or_default().to_owned(),
            None,
        ),
    }
}

fn har_request(options: &Value) -> Value {
    let (text, encoding) = body_of(options);
    let mut request = json!({
        "method": method_of(options),
        "url": url_of(options),
        "httpVersion": HTTP_VERSION,
        "headers": header_list(&options["headers"]),
        "queryString": [],
        "cookies": [],
        "headersSize": UNKNOWN_SIZE,
        "bodySize": text.len(),
    });

    if !text.is_empty() {
        request["postData"] =
            json!({ "mimeType": content_type(&options["headers"]), "text": text });

        if let Some(encoding) = encoding {
            request["postData"]["encoding"] = Value::from(encoding);
        }
    }

    request
}

fn har_response(response: &Value) -> Value {
    let (text, encoding) = body_of(response);
    let mut content = json!({
        "size": text.len(),
        "mimeType": content_type(&response["headers"]),
        "text": text,
    });

    if let Some(encoding) = encoding {
        content["encoding"] = Value::from(encoding);
    }

    let mut answer = json!({
        "status": response["status"].as_i64().unwrap_or_default(),
        "statusText": "",
        "httpVersion": HTTP_VERSION,
        "headers": header_list(&response["headers"]),
        "cookies": [],
        "content": content,
        "redirectURL": "",
        "headersSize": UNKNOWN_SIZE,
        "bodySize": UNKNOWN_SIZE,
    });

    if let Some(error) = response["error"].as_str() {
        answer["_error"] = Value::from(error);
    }

    answer
}

fn replayed_response(entry: &Value) -> Option<((String, String), Value)> {
    let request = &entry["request"];
    let response = &entry["response"];
    let url = request["url"].as_str()?.to_owned();
    let method = request["method"]
        .as_str()
        .unwrap_or("GET")
        .to_ascii_uppercase();
    let status = response["status"].as_i64().unwrap_or_default();
    let text = response["content"]["text"].as_str().unwrap_or_default();
    let mut answer = json!({
        "status": status,
        "ok": OK_STATUSES.contains(&status),
        "url": url,
        "headers": header_map(&response["headers"]),
        "body": "",
    });

    if response["content"]["encoding"].as_str() == Some(BASE64) {
        answer["body_base64"] = Value::from(text);
    } else {
        answer["body"] = Value::from(text);
    }

    if let Some(error) = response["_error"].as_str() {
        answer["error"] = Value::from(error);
    }

    Some(((method, url), answer))
}

impl Har {
    pub fn started(&mut self, request: u64, options: &Value, at_ms: i64) {
        self.started.insert(
            request,
            Started {
                at_ms,
                options: options.clone(),
            },
        );
    }

    pub fn completed(&mut self, request: u64, response: &Value, at_ms: i64) {
        let Some(started) = self.started.remove(&request) else {
            return;
        };

        let took = (at_ms - started.at_ms).max(0);

        if self.entries.len() == KEPT_ENTRIES {
            self.entries.pop_front();
        }

        self.last_id += 1;
        self.entries.push_back(json!({
            "_id": self.last_id,
            "startedDateTime": gateway_timestamp(started.at_ms),
            "_began_ms": started.at_ms,
            "time": took,
            "request": har_request(&started.options),
            "response": har_response(response),
            "cache": {},
            "timings": { "send": 0, "wait": took, "receive": 0 },
        }));
    }

    pub fn cancelled(&mut self, request: u64) {
        self.started.remove(&request);
    }

    pub fn export(&self, version: &str) -> Value {
        json!({
            "log": {
                "version": HAR_VERSION,
                "creator": { "name": "astral studio", "version": version },
                "entries": self.entries,
            }
        })
    }

    /// The answers that came with text, oldest first, and when each came.
    pub fn heard(&self) -> Vec<Heard> {
        let mut heard: Vec<Heard> = self
            .entries
            .iter()
            .filter_map(|entry| {
                let content = &entry["response"]["content"];
                let began = entry["_began_ms"].as_f64()?;

                Some(Heard {
                    reply: WebReply {
                        url: entry["request"]["url"].as_str()?.to_owned(),
                        status: u16::try_from(entry["response"]["status"].as_i64()?).ok()?,
                        body: content["encoding"]
                            .is_null()
                            .then(|| content["text"].as_str())??
                            .to_owned(),
                    },
                    at_ms: began + entry["time"].as_f64().unwrap_or_default(),
                })
            })
            .collect();

        heard.sort_by(|one, other| one.at_ms.total_cmp(&other.at_ms));

        heard
    }

    /// The requests that were answered, newest first.
    pub fn list(&self) -> Vec<Exchange> {
        self.entries
            .iter()
            .rev()
            .filter_map(|entry| {
                let (request, response) = (&entry["request"], &entry["response"]);

                Some(Exchange {
                    id: entry["_id"].as_u64()?,
                    method: request["method"].as_str()?.to_owned(),
                    url: request["url"].as_str()?.to_owned(),
                    status: response["status"].as_i64()?,
                    error: response["_error"].as_str().map(str::to_owned),
                    took: entry["time"].as_i64()?,
                    is_text: response["content"]["encoding"].is_null(),
                })
            })
            .collect()
    }

    /// The text that answered a request.
    pub fn body(&self, id: u64) -> Option<String> {
        self.entries
            .iter()
            .find(|entry| entry["_id"] == id)
            .and_then(|entry| entry["response"]["content"]["text"].as_str())
            .map(str::to_owned)
    }

    /// Answers every later request for these addresses, in place of all kept before.
    pub fn keep(&mut self, answers: &[KeptAnswer]) {
        self.kept = answers
            .iter()
            .map(|answer| {
                let url = answer.url.clone();
                let response = json!({
                    "status": answer.status,
                    "ok": OK_STATUSES.contains(&answer.status),
                    "url": url,
                    "headers": {},
                    "body": answer.body,
                });

                ((answer.method.to_ascii_uppercase(), url), response)
            })
            .collect();
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn load(&mut self, har: &Value) -> usize {
        self.replay.clear();
        let entries = har["log"]["entries"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();

        for (key, answer) in entries.iter().filter_map(replayed_response) {
            self.replay.entry(key).or_default().push_back(answer);
        }

        self.replay.values().map(VecDeque::len).sum()
    }

    pub fn stop_replay(&mut self) {
        self.replay.clear();
    }

    pub fn replaying(&self) -> bool {
        !self.replay.is_empty()
    }

    pub fn answer(&mut self, options: &Value) -> Option<Value> {
        let address = (method_of(options), url_of(options));

        if let Some(kept) = self.kept.get(&address) {
            return Some(kept.clone());
        }

        let answers = self.replay.get_mut(&address)?;

        if answers.len() > 1 {
            answers.pop_front()
        } else {
            answers.front().cloned()
        }
    }
}
