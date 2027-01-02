use std::cell::RefCell;

use astral_core::lua::api::Mode;
use astral_core::lua::handle::OwnedLua;
use astral_core::lua::host::test_globals;
use astral_core::lua::libraries;
use astral_pluto_vm::{Error, Value, Vm};
use serde_json::json;

use crate::vm_json::{from_json, to_json};
use crate::vm_runner::library;

const CALENDAR: [&str; 9] = [
    "parse",
    "parts",
    "from_parts",
    "add",
    "start_of",
    "days_between",
    "zone",
    "zones",
    "set_zone",
];

const CALL: &str = "local name, text = ...
local given = json.decode(text)
return json.encode({ calendar[name](table.unpack(given.values, 1, given.count)) })";

fn host() -> OwnedLua {
    let mut lua = OwnedLua::new();
    let _ = libraries::open_base(&mut lua);
    let _ = libraries::open_table(&mut lua);
    lua.set_global("table");
    test_globals::install(&mut lua);

    lua
}

thread_local! {
    static HOST: RefCell<OwnedLua> = RefCell::new(host());
}

/// Runs a function of the phone's own code, which works on another kind of VM.
fn call(name: &str, arguments: &str) -> Result<String, String> {
    HOST.with_borrow_mut(|lua| {
        if lua.load(CALL.as_bytes(), "=calendar", Mode::Text) {
            lua.push_str(name);
            lua.push_str(arguments);
            lua.pcall(2, 1);
        }

        let answer = lua.text(-1).unwrap_or_default();
        lua.pop(1);

        if answer.starts_with(['[', '{']) {
            Ok(answer)
        } else {
            Err(answer)
        }
    })
}

fn hosted(name: &'static str) -> Value {
    Value::native(name, move |vm, arguments| {
        let values = arguments
            .iter()
            .map(to_json)
            .collect::<Result<Vec<_>, _>>()?;
        let given = json!({ "count": values.len(), "values": values });
        let answer = call(name, &given.to_string()).map_err(Error::message)?;
        let answer: Vec<serde_json::Value> = serde_json::from_str(&answer).unwrap_or_default();

        Ok(answer.iter().map(|value| from_json(vm, value)).collect())
    })
}

pub fn calendar(vm: &mut Vm) -> Value {
    HOST.with_borrow_mut(|lua| test_globals::install(lua));
    let functions = CALENDAR.map(|name| (name, hosted(name))).into();

    Value::Table(library(vm, functions))
}
