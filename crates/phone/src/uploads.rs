use astral_core::network::http_answer::shaped;
use astral_world::UPLOADS;
use serde_json::{Value, json};

/// Takes a file sent to one of the upload addresses the simulated Discord gave out, as Discord's storage does.
pub fn stored(options: &Value) -> Option<Value> {
    let url = options["url"]
        .as_str()
        .filter(|url| url.starts_with(UPLOADS))?;
    let is_put = options["method"]
        .as_str()
        .is_some_and(|method| method.eq_ignore_ascii_case("put"));

    Some(shaped(
        url,
        if is_put { 200 } else { 403 },
        &json!({}),
        Vec::new(),
        false,
        "h3",
    ))
}
