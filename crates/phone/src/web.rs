//! Answers what addons ask of other servers with answers someone chose.

use std::collections::{BTreeMap, BTreeSet};

use astral_core::app::kept_requests::{self, Asked, address_of};
use astral_core::lua::missing_fields;
use astral_core::network::http_answer::{failure, shaped};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const UNREACHABLE: &str = "The Internet connection appears to be offline.";
const PROTOCOL: &str = "h2";
const JSON: &str = "application/json";
const HTML: &str = "text/html; charset=utf-8";

/// What a server answers to every request for one address, whatever its query. Status 0 means that it cannot
/// be reached. A text is sent as it is, and anything else as JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WebAnswer {
    pub url: String,
    pub status: u16,
    #[serde(default)]
    pub body: Value,
}

impl WebAnswer {
    fn text(&self) -> String {
        match &self.body {
            Value::Null => String::new(),
            Value::String(text) => text.clone(),
            body => body.to_string(),
        }
    }

    fn response(&self, url: &str) -> Value {
        if self.status == 0 {
            return failure(url, UNREACHABLE);
        }

        let text = self.text();

        let kind = if serde_json::from_str::<Value>(&text).is_ok() {
            JSON
        } else {
            HTML
        };

        shaped(
            url,
            self.status,
            &json!({ "content-type": kind }),
            text.into_bytes(),
            false,
            PROTOCOL,
        )
    }
}

fn address_in(asked: &Asked) -> &str {
    address_of(asked.options["url"].as_str().unwrap_or_default())
}

/// The answers chosen so far, and the requests that wait for one.
#[derive(Default)]
pub struct Web {
    is_kept: bool,
    answers: Vec<WebAnswer>,
    waiting: Vec<Asked>,
    /// When to stop answering, on a phone someone goes on using.
    ends_ms: Option<f64>,
    /// The addresses that gave each watched text, by its number.
    given: Option<BTreeMap<usize, BTreeSet<String>>>,
}

impl Web {
    /// Keeps every request on the phone until it is answered here, or lets them go out again.
    pub fn keep_everything(&mut self, on: bool) {
        *self = Self {
            is_kept: on,
            ..Self::default()
        };

        kept_requests::keep(on);
    }

    /// Lets requests for `address` wait for an answer from now on.
    pub fn expect(&mut self, address: &str) {
        self.is_kept = true;
        kept_requests::keep_for(address);
    }

    pub fn give(&mut self, answer: WebAnswer) {
        self.expect(&answer.url);
        let address = address_of(&answer.url).to_owned();
        self.answers
            .retain(|known| address_of(&known.url) != address);
        self.answers.push(answer);
    }

    /// Forgets the answers and the requests that wait for one.
    pub fn forget(&mut self, watches: bool) {
        kept_requests::take();
        missing_fields::stop();
        self.answers.clear();
        self.waiting.clear();
        self.given = watches.then(BTreeMap::new);
    }

    fn collect(&mut self) {
        if self.is_kept {
            self.waiting.append(&mut kept_requests::take());
        }
    }

    fn chosen(&self, asked: &Asked) -> Option<&WebAnswer> {
        let address = address_in(asked);

        self.answers
            .iter()
            .find(|answer| address_of(&answer.url) == address)
    }

    /// Whether the next [`Self::deliver`] answers something.
    pub fn is_coming(&mut self) -> bool {
        self.collect();

        self.waiting
            .iter()
            .any(|asked| self.chosen(asked).is_some())
    }

    /// Stops answering at `at_ms`.
    pub fn end_at(&mut self, at_ms: f64) {
        self.ends_ms = Some(at_ms);
    }

    pub fn deliver(&mut self, now_ms: f64) {
        self.collect();

        for asked in std::mem::take(&mut self.waiting) {
            let Some(answer) = self.chosen(&asked).cloned() else {
                self.waiting.push(asked);
                continue;
            };

            if let Some(given) = &mut self.given
                && !answer.body.is_string()
            {
                given
                    .entry(missing_fields::watch_text(&answer.text()))
                    .or_default()
                    .insert(answer.url.clone());
            }

            let url = asked.options["url"].as_str().unwrap_or_default();
            kept_requests::answer(asked.request, &answer.response(url));
        }

        if self.ends_ms.is_some_and(|ends_ms| now_ms >= ends_ms) {
            self.keep_everything(false);
        }
    }

    /// The addresses that wait for an answer, each once.
    pub fn unanswered(&mut self) -> BTreeSet<String> {
        self.collect();

        self.waiting
            .iter()
            .map(|asked| address_in(asked).to_owned())
            .collect()
    }

    /// The fields addons looked for in vain, each with the address whose answer lacked it.
    pub fn missing(&mut self) -> Vec<(String, missing_fields::Missing)> {
        let given = self.given.take().unwrap_or_default();

        missing_fields::stop()
            .into_iter()
            .flat_map(|missing| {
                given
                    .get(&missing.text)
                    .into_iter()
                    .flatten()
                    .map(move |url| (url.clone(), missing.clone()))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}
