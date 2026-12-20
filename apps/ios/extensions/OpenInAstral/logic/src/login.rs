use serde::{Deserialize, Serialize};

use crate::url::{form_encode, fragment_parameter};

pub const LIFETIME_MILLISECONDS: f64 = 600_000.0;
const FRAGMENT_PARAMETER: &str = "astral-browser-login";
const MAXIMUM_STATE_LENGTH: usize = 128;
const MINIMUM_TOKEN_LENGTH: usize = 20;
const MINIMUM_KEY_LENGTH: usize = 16;
const RETURN_TO: &str = "astral://-/channels/@me";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub state: String,
    pub created_at: f64,
    #[serde(default)]
    pub returning: bool,
}

pub fn capture(hash: &str, now: f64) -> Option<Session> {
    let state = fragment_parameter(hash, FRAGMENT_PARAMETER)?;
    (!state.is_empty() && state.len() <= MAXIMUM_STATE_LENGTH).then_some(Session {
        state,
        created_at: now,
        returning: false,
    })
}

pub fn restore(stored: &str, now: f64) -> Option<Session> {
    let session: Session = serde_json::from_str(stored).ok()?;
    (now - session.created_at <= LIFETIME_MILLISECONDS).then_some(session)
}

pub fn remaining(created_at: f64, now: f64) -> f64 {
    (LIFETIME_MILLISECONDS - (now - created_at)).max(0.0)
}

pub fn handoff(token: &str, key: &str) -> Option<String> {
    if token.len() < MINIMUM_TOKEN_LENGTH || key.len() < MINIMUM_KEY_LENGTH {
        return None;
    }

    Some(format!(
        "astral://?handoff_token={}&handoff_key={}&redirect_to={}",
        form_encode(token),
        form_encode(key),
        form_encode(RETURN_TO)
    ))
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Status {
    pub message: &'static str,
    pub returns: bool,
}

pub fn status(event: &str) -> Option<Status> {
    let (message, returns) = match event {
        "waiting" => ("status_waiting", false),
        "timed_out" => ("status_timed_out", false),
        "returning" => ("status_returning", true),
        "ready" => ("status_ready", true),
        "handoff-failed" => ("status_retrying", false),
        _ => return None,
    };

    Some(Status { message, returns })
}

#[cfg(test)]
mod status_tests {
    use super::*;

    #[test]
    fn only_a_finished_handoff_offers_the_way_back() {
        assert_eq!(status("ready").map(|status| status.returns), Some(true));
        assert_eq!(status("waiting").map(|status| status.returns), Some(false));
    }

    #[test]
    fn stages_without_a_message_stay_quiet() {
        assert_eq!(status("reader-loaded"), None);
    }
}
