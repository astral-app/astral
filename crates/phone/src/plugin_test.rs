use std::fmt::Write as _;

use serde::Deserialize;
use serde_json::Value;

use crate::journal::{Cause, Journal};
use crate::scenario::Written;

const RECORDER: &str = r#"local calls = {}
local handlers = {}
local values = {}

local fn first_argument(...)
	return (...)
end

local RETURNS = {
	["astral.i18n.t"] = first_argument,
	["astral.settings.get"] = fn(key, fallback)
		if values[key] == nil then
			return fallback
		end
		return values[key]
	end,
	["astral.settings.set"] = fn(key, value)
		values[key] = value
	end,
}

local fn recorder(path)
	return setmetatable({}, {
		__index = fn(self, name)
			local child = recorder(path .. "." .. name)
			rawset(self, name, child)
			return child
		end,
		__call = fn(_, ...)
			local arguments = table.pack(...)
			calls[#calls + 1] = path
			if path == "astral.events.on" then
				local list = handlers[arguments[1]] or {}
				list[#list + 1] = arguments[arguments.n]
				handlers[arguments[1]] = list
			end
			local answer = RETURNS[path]
			if answer then
				return answer(...)
			end
		end,
	})
end

astral = recorder("astral")
"#;

const HELPERS: &str = r#"
local fn fire(event, payload)
	for _, handler in ipairs(handlers[event] or {}) do
		handler(payload)
	end
end

local fn expect_calls(from, wanted, step)
	local index = from
	for _, path in ipairs(wanted) do
		repeat
			index += 1
		until index > #calls or calls[index] == path
		assert(index <= #calls, step .. ": expected a call to " .. path)
	end
end
"#;

#[derive(Deserialize)]
pub struct ObservedCall {
    pub id: u64,
    pub plugin: String,
    pub path: String,
}

fn lua_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');

    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if control.is_control() => {
                let _ = write!(out, "\\u{{{:x}}}", control as u32);
            }
            other => out.push(other),
        }
    }

    out.push('"');
    out
}

fn is_name(key: &str) -> bool {
    key.chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && key
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
}

fn lua_value(value: &Value) -> String {
    match value {
        Value::Null => "nil".to_owned(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => lua_string(text),
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(lua_value).collect();
            format!("{{ {} }}", items.join(", "))
        }
        Value::Object(fields) => {
            let fields: Vec<String> = fields
                .iter()
                .filter(|(_, value)| !value.is_null())
                .map(|(key, value)| {
                    let key = if is_name(key) {
                        key.clone()
                    } else {
                        format!("[{}]", lua_string(key))
                    };
                    format!("{key} = {}", lua_value(value))
                })
                .collect();
            format!("{{ {} }}", fields.join(", "))
        }
    }
}

fn cause_text(cause: &Cause) -> String {
    let described = serde_json::to_value(cause).unwrap_or_default();
    let detail = ["label", "route", "name"]
        .iter()
        .find_map(|field| described[field].as_str());

    match (described["kind"].as_str(), detail) {
        (Some(kind), Some(detail)) => format!("{kind} {detail}"),
        (Some(kind), None) => kind.to_owned(),
        _ => "step".to_owned(),
    }
}

fn full_path(path: &str) -> String {
    if path.starts_with("astral.") {
        path.to_owned()
    } else {
        format!("astral.{path}")
    }
}

fn calls_between<'a>(
    calls: &'a [ObservedCall],
    plugin: &str,
    after: u64,
    until: u64,
) -> Vec<&'a str> {
    calls
        .iter()
        .filter(|call| call.plugin == plugin && call.id > after && call.id <= until)
        .map(|call| call.path.as_str())
        .collect()
}

fn expectation(out: &mut String, step: &str, paths: &[&str]) {
    if paths.is_empty() {
        return;
    }

    let wanted: Vec<String> = paths
        .iter()
        .map(|path| lua_string(&full_path(path)))
        .collect();
    let _ = writeln!(
        out,
        "expect_calls(before, {{ {} }}, {})",
        wanted.join(", "),
        lua_string(step)
    );
}

pub fn write_plugin_test(
    journal: &Journal,
    plugin: &str,
    calls: &[ObservedCall],
    from: u64,
    to: u64,
) -> Written {
    let moments: Vec<_> = journal
        .moments()
        .filter(|moment| moment.id > from && moment.id <= to)
        .collect();
    let last_call = calls.iter().map(|call| call.id).max().unwrap_or(0);
    let mut missed = Vec::new();
    let mut steps = String::new();
    let mut loaded = false;

    for (index, moment) in moments.iter().enumerate() {
        let until = moments
            .get(index + 1)
            .map_or(last_call, |next| next.activity);
        let observed = calls_between(calls, plugin, moment.activity, until);

        match &moment.cause {
            Cause::Addon { .. } if !loaded => {
                loaded = true;
                steps.push_str("\nlocal before = 0\ndofile(arg[1])\n");
                expectation(&mut steps, "loading main.lua", &observed);
            }
            Cause::Gateway { event, data } => {
                let _ = writeln!(
                    steps,
                    "\nbefore = #calls\nfire(\"gateway\", {{ type = {}, data = {} }})",
                    lua_string(event),
                    lua_value(data)
                );
                expectation(&mut steps, &format!("after {event}"), &observed);
            }
            Cause::Start | Cause::Phone | Cause::Addon { .. } => {}
            other => missed.push(cause_text(other)),
        }
    }

    let load = if loaded {
        String::new()
    } else {
        "\nlocal before = 0\ndofile(arg[1])\n".to_owned()
    };

    Written {
        text: format!("{RECORDER}{HELPERS}{load}{steps}"),
        missed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payloads_become_lua_tables() {
        let value = serde_json::json!({
            "id": "1",
            "count": 2,
            "nested": { "ok": true, "gone": null },
            "list": [1, "two"],
            "odd-key": "a\"b",
        });

        assert_eq!(
            lua_value(&value),
            "{ id = \"1\", count = 2, nested = { ok = true }, list = { 1, \"two\" }, [\"odd-key\"] = \"a\\\"b\" }"
        );
    }

    #[test]
    fn calls_are_scoped_to_the_plugin_and_moment() {
        let calls = [
            ObservedCall {
                id: 1,
                plugin: "a".into(),
                path: "ui.patch".into(),
            },
            ObservedCall {
                id: 2,
                plugin: "b".into(),
                path: "log".into(),
            },
            ObservedCall {
                id: 3,
                plugin: "a".into(),
                path: "astral.toast".into(),
            },
        ];

        assert_eq!(calls_between(&calls, "a", 0, 2), ["ui.patch"]);
        assert_eq!(calls_between(&calls, "a", 1, 3), ["astral.toast"]);
        assert_eq!(full_path("ui.patch"), "astral.ui.patch");
    }
}
