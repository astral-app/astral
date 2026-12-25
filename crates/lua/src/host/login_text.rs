//! Takes logins out of what addons hear of the phone's calls and events.

use serde_json::Value;

use crate::support::bytes::percent_decoded;

const MASK: &str = "•••";
const DEEPEST_ADDRESS: usize = 4;

const SECRET_NAMES: [&str; 9] = [
    "authorization",
    "captchakey",
    "cookie",
    "handoffkey",
    "password",
    "sessionid",
    "setcookie",
    "ticket",
    "xfingerprint",
];

const SECRET_ENDINGS: [&str; 3] = ["token", "secret", "password"];

const SECRET_PARAMETERS: [&str; 2] = ["code", "key"];

fn plain_name(name: &str) -> String {
    name.chars()
        .filter(|letter| letter.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn names_login(name: &str) -> bool {
    name.split('|').map(plain_name).any(|name| {
        SECRET_NAMES.contains(&name.as_str())
            || SECRET_ENDINGS.iter().any(|ending| name.ends_with(ending))
    })
}

fn is_secret_parameter(name: &str) -> bool {
    names_login(name) || SECRET_PARAMETERS.contains(&plain_name(name).as_str())
}

fn masked_parameter(parameter: &str, depth: usize) -> Option<String> {
    let (name, value) = parameter.split_once('=')?;

    let hides = !value.is_empty()
        && (is_secret_parameter(&percent_decoded(name))
            || masked_address(&percent_decoded(value), depth + 1).is_some());

    hides.then(|| format!("{name}={MASK}"))
}

fn masked_address(text: &str, depth: usize) -> Option<String> {
    if depth > DEEPEST_ADDRESS {
        return Some(MASK.to_owned());
    }

    let start = text.find(['?', '#'])?;
    let mut masked = text[..start].to_owned();
    let mut hidden = false;

    for piece in text[start..].split_inclusive(['?', '#', '&']) {
        let (parameter, separator) = match piece.strip_suffix(['?', '#', '&']) {
            Some(parameter) => (parameter, &piece[parameter.len()..]),
            None => (piece, ""),
        };

        match masked_parameter(parameter, depth) {
            Some(parameter) => {
                hidden = true;
                masked.push_str(&parameter);
            }
            None => masked.push_str(parameter),
        }

        masked.push_str(separator);
    }

    hidden.then_some(masked)
}

fn mask_text(text: &mut String) {
    if let Some(masked) = masked_address(text, 0) {
        *text = masked;
    }

    if let Some(masked) = crate::discord::session_credentials::without_login(text, MASK) {
        *text = masked;
    }
}

fn mask_items(items: &mut [Value]) {
    if let [Value::String(name), value] = items
        && names_login(name)
    {
        *value = MASK.into();
        return;
    }

    items.iter_mut().for_each(mask);
}

pub fn mask(value: &mut Value) {
    match value {
        Value::String(text) => mask_text(text),
        Value::Array(items) => mask_items(items),
        Value::Object(fields) => {
            for (name, value) in fields {
                if names_login(name) && !value.is_null() {
                    *value = MASK.into();
                } else {
                    mask(value);
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::mask;

    fn masked(mut value: Value) -> Value {
        mask(&mut value);
        value
    }

    #[test]
    fn fields_and_headers_that_name_a_login_are_hidden() {
        assert_eq!(
            masked(json!({
                "level": 2,
                "Set-Cookie": "a=b",
                "access_token|other": "abc",
                "headers": [["Authorization", "abc"], ["accept", "text/html"]],
            })),
            json!({
                "level": 2,
                "Set-Cookie": "•••",
                "access_token|other": "•••",
                "headers": [["Authorization", "•••"], ["accept", "text/html"]],
            })
        );
    }

    #[test]
    fn addresses_keep_all_but_their_secrets() {
        assert_eq!(
            masked(json!(
                "https://a.test/x?size=5&handoff_token=abc&to=b#access_token=def"
            )),
            json!("https://a.test/x?size=5&handoff_token=•••&to=b#access_token=•••")
        );
        assert_eq!(
            masked(json!(
                "https://a.test/?to=https%3A%2F%2Fb.test%2F%3Ftoken%3Dabc&size=5"
            )),
            json!("https://a.test/?to=•••&size=5")
        );
        assert_eq!(
            masked(json!("https://a.test/x?ex=1&is=2&hm=3")),
            json!("https://a.test/x?ex=1&is=2&hm=3")
        );
    }

    #[test]
    fn the_known_login_is_hidden_wherever_it_appears() {
        crate::discord::session_credentials::remember_from_frame(
            &json!({ "op": 2, "d": { "token": "known.login" } }),
        );
        assert_eq!(
            masked(json!(["say known.login now"])),
            json!(["say ••• now"])
        );
    }
}
