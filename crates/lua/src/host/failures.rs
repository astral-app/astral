//! Sorts what went wrong into the few kinds an addon can act on, so none has to read an English text.

use crate::enums::Failure;
use crate::handle::Lua;

const LOST: [&str; 11] = [
    "host not found",
    "connection failed",
    "connection refused",
    "connection reset",
    "connection closed",
    "network is unreachable",
    "network is down",
    "no route to host",
    "not connected",
    "appears to be offline",
    "failed to lookup address",
];
const LATE: [&str; 3] = ["timeout", "timed out", "stalled"];
const REFUSED: [&str; 6] = [
    "permission denied",
    "permission '",
    "is not listed in network_hosts",
    "declined",
    " needs '",
    "; it declares '",
];
const OVER: [&str; 7] = [
    "at most",
    "exceed",
    "too many",
    "too large",
    "larger than",
    " is over ",
    "does not fit",
];
const UNAVAILABLE: [&str; 2] = ["unavailable", "could not"];
const UNAUTHORIZED: i64 = 401;
const FORBIDDEN: i64 = 403;
const NOT_FOUND: i64 = 404;
const REQUEST_TIMEOUT: i64 = 408;
const GONE: i64 = 410;
const CONTENT_TOO_LARGE: i64 = 413;
const TOO_MANY_REQUESTS: i64 = 429;
const FIRST_SERVER_ERROR: i64 = 500;
const LAST_SERVER_ERROR: i64 = 599;
const OURS: &str = "astral.";

fn names_any(text: &str, known: &[&str]) -> bool {
    known.iter().any(|part| text.contains(part))
}

/// Why a request brought nothing useful, or nothing when it did.
pub fn of_response(status: i64, ok: bool, error: Option<&str>) -> Option<Failure> {
    if ok && error.is_none() {
        return None;
    }

    let error = error.unwrap_or_default().to_lowercase();

    Some(match status {
        _ if names_any(&error, &OVER) => Failure::Limit,
        UNAUTHORIZED | FORBIDDEN => Failure::Refused,
        NOT_FOUND | GONE => Failure::Missing,
        REQUEST_TIMEOUT => Failure::Timeout,
        CONTENT_TOO_LARGE | TOO_MANY_REQUESTS => Failure::Limit,
        FIRST_SERVER_ERROR..=LAST_SERVER_ERROR => Failure::Server,
        0 if names_any(&error, &REFUSED) => Failure::Refused,
        0 if names_any(&error, &LATE) => Failure::Timeout,
        0 if names_any(&error, &LOST) => Failure::Offline,
        _ => Failure::Other,
    })
}

/// What kind of refusal an error text of astral's own is.
pub fn of_error(text: &str) -> Option<Failure> {
    if names_any(text, &REFUSED) {
        Some(Failure::Refused)
    } else if !text.contains(OURS) {
        None
    } else if names_any(text, &OVER) {
        Some(Failure::Limit)
    } else if names_any(text, &UNAVAILABLE) {
        Some(Failure::Unavailable)
    } else {
        Some(Failure::Invalid)
    }
}

pub fn error_kind(lua: &mut Lua) -> crate::api::Outcome {
    match lua.text(1).as_deref().and_then(of_error) {
        Some(kind) => lua.push_str(kind.value()),
        None => lua.push_nil(),
    }

    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_permission_counts_as_refused() {
        for text in [
            "permission 'ui.navigate' is not declared in manifest.toml",
            "permission 'network' is turned off",
            "permission 'network' is waiting for an answer",
        ] {
            assert_eq!(of_error(text), Some(Failure::Refused), "{text}");
        }
    }

    #[test]
    fn a_request_fails_in_a_way_an_addon_can_tell_apart() {
        let lost = |error: &str| of_response(0, false, Some(error));

        assert_eq!(of_response(200, true, None), None);
        assert_eq!(of_response(204, true, None), None);
        assert_eq!(
            lost("request failed: host not found"),
            Some(Failure::Offline)
        );
        assert_eq!(
            lost("request failed: io: Network is unreachable (os error 51)"),
            Some(Failure::Offline)
        );
        assert_eq!(
            lost("The Internet connection appears to be offline."),
            Some(Failure::Offline)
        );
        assert_eq!(
            lost("request failed: timeout: global"),
            Some(Failure::Timeout)
        );
        assert_eq!(lost("permission denied"), Some(Failure::Refused));
        assert_eq!(lost("request failed"), Some(Failure::Other));
        assert_eq!(
            of_response(200, false, Some("response body exceeds 1 MiB")),
            Some(Failure::Limit)
        );
        assert_eq!(of_response(429, false, None), Some(Failure::Limit));
        assert_eq!(of_response(403, false, None), Some(Failure::Refused));
        assert_eq!(of_response(404, false, None), Some(Failure::Missing));
        assert_eq!(of_response(502, false, None), Some(Failure::Server));
        assert_eq!(of_response(400, false, None), Some(Failure::Other));
    }

    #[test]
    fn an_error_of_astrals_own_has_a_kind() {
        let of = |text: &str| of_error(&format!("main.lua:12: {text}"));

        assert_eq!(
            of("astral.files.write: at most 256 files per plugin"),
            Some(Failure::Limit)
        );
        assert_eq!(
            of("astral.net.request: example.com is not listed in network_hosts"),
            Some(Failure::Refused)
        );
        assert_eq!(
            of("astral.ui.alert: could not show the dialog"),
            Some(Failure::Unavailable)
        );
        assert_eq!(
            of("astral.ui.share_file: give a file name"),
            Some(Failure::Invalid)
        );
        assert_eq!(of("attempt to index a nil value"), None);
    }
}
