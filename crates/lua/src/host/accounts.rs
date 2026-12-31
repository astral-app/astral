use serde_json::{Value, json};

use super::api::Outcome;
use crate::api::Type;
use crate::discord::cache as discord;
use crate::handle::Lua;
use crate::host;
use crate::plugins::capability::Capability;
use crate::wire::host_send;

const READ: &str = "Storage.get";
const LIST: &str = "multi:accounts";
const FIELDS: [&str; 4] = ["id", "username", "global_name", "avatar"];

fn account(record: &Value, current: Option<&str>) -> Option<Value> {
    let id = record.get("id")?.as_str()?;
    let mut account = json!({ "current": current == Some(id) });

    for field in FIELDS {
        if let Some(text) = record.get(field).and_then(Value::as_str) {
            account[field] = json!(text);
        }
    }

    Some(account)
}

/// The accounts in Discord's own list, with the signed-in one first and nothing but public fields.
pub fn listed(stored: &[u8], current: Option<&str>) -> Vec<Value> {
    let records: Vec<Value> = serde_json::from_slice(stored).unwrap_or_default();
    let mut accounts: Vec<Value> = records
        .iter()
        .filter_map(|record| account(record, current))
        .collect();

    if let Some(current) = current
        && !accounts.iter().any(|account| account["id"] == current)
    {
        let record =
            discord::user(current).unwrap_or_else(|| std::sync::Arc::new(json!({ "id": current })));
        accounts.extend(account(&record, Some(current)));
    }

    accounts.sort_by_key(|account| account["current"] != true);
    accounts
}

fn answer(request: u64, stored: &[u8]) {
    let current = discord::current_user();
    let accounts = listed(stored, current.as_deref());
    host::complete_phoenix_call(request, Ok(Value::Array(accounts)));
}

pub fn accounts(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordAccounts)?;
    lua.check_type(1, Type::Function)?;
    let plugin = super::phoenix::caller(lua)?;
    let request = super::phoenix::keep_callback(lua, plugin, 1)?;
    let asked = host_send::call_json_with_body(
        READ,
        &json!({ "key": LIST, "secure": true }),
        &[],
        Box::new(move |_, stored| answer(request, stored)),
    );

    if asked.is_err() {
        astral_base::executor::spawn(move || answer(request, &[]));
    }

    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_fields_leave_the_list() {
        let stored = br#"[
            {"id":"1","username":"one","token":"secret","avatar":"a"},
            {"id":"2","username":"two","global_name":"Two","avatar":null}
        ]"#;

        assert_eq!(
            listed(stored, Some("2")),
            [
                json!({ "id": "2", "username": "two", "global_name": "Two", "current": true }),
                json!({ "id": "1", "username": "one", "avatar": "a", "current": false }),
            ]
        );
    }

    #[test]
    fn a_list_that_cannot_be_read_is_empty() {
        assert!(listed(b"", None).is_empty());
        assert!(listed(b"{}", None).is_empty());
    }
}
