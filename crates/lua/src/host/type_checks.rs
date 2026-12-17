use core::ffi::c_int;
use std::sync::OnceLock;

use serde_json::{Value, json};

use crate::api::LuaState;
use crate::handle::Lua;
use crate::host::api::{Outcome, guarded};
use crate::host::{self as host, Plugin};
use crate::plugins::api_signatures;

const CHECKER: &str = r#"
local signatures, warn, note = ...
local warned = {}

local function kind_of(value)
    local kind = type(value)
    if kind == "userdata" then
        return "table"
    end
    return kind
end

local function accepts(kinds, kind)
    for _, allowed in ipairs(kinds) do
        if allowed == kind then
            return true
        end
    end
    return false
end

local function check(path, params, ...)
    for index, param in ipairs(params) do
        local kinds = param.kinds
        if kinds then
            local kind = kind_of((select(index, ...)))
            if not accepts(kinds, kind) then
                local key = path .. "\0" .. index .. "\0" .. kind
                if not warned[key] then
                    warned[key] = true
                    warn("astral." .. path .. ": argument " .. index .. " '" .. param.name
                        .. "' expects " .. table.concat(kinds, " or ") .. ", got " .. kind)
                end
            end
        end
    end
end

local function wrap(path, params)
    local holder, key = astral, nil
    for part in string.gmatch(path, "[^.]+") do
        if key then
            if type(holder) ~= "table" then
                return
            end
            holder = holder[key]
        end
        key = part
    end
    if type(holder) ~= "table" then
        return
    end
    local original = holder[key]
    if type(original) ~= "function" then
        return
    end
    holder[key] = function(...)
        note(path, ...)
        check(path, params, ...)
        return original(...)
    end
end

for _, signature in ipairs(signatures) do
    wrap(signature.path, signature.params)
end
"#;

fn signatures() -> &'static Value {
    static ENCODED: OnceLock<Value> = OnceLock::new();

    ENCODED.get_or_init(|| {
        let listed: Vec<Value> = api_signatures::library()
            .iter()
            .map(|signature| {
                let params: Vec<Value> = signature
                    .params
                    .iter()
                    .map(|param| json!({"name": param.name, "kinds": param.kinds}))
                    .collect();
                json!({"path": signature.path, "params": params})
            })
            .collect();
        Value::Array(listed)
    })
}

fn warn(lua: &mut Lua) -> Outcome {
    let message = lua.check_text(1)?;
    let plugin = unsafe { &*host::plugin_of(lua.as_ptr()) };
    let line = format!("{} type check: {message}", plugin.identifier());
    crate::support::log::log(crate::support::log::WARNING, "plugin", &line);
    host::developer_log(&line);

    Ok(0)
}

unsafe extern "C" fn astral_lua_type_warning(state: *mut LuaState) -> c_int {
    unsafe { guarded(state, warn) }
}

unsafe extern "C" fn astral_lua_note_call(state: *mut LuaState) -> c_int {
    super::activity::called(&mut unsafe { Lua::from_raw(state) });

    0
}

pub(crate) fn install(plugin: *mut Plugin) -> bool {
    let Some(mut lua) = (unsafe { (*plugin).lua() }) else {
        return false;
    };

    if lua.load(CHECKER.as_bytes(), c"=astral.type_checks", c"t") != crate::api::OK {
        let message = lua.text(-1).unwrap_or_default();
        lua.pop(1);
        host::report(plugin, "type checks", &message);
        return false;
    }

    lua.push_json(signatures(), 0);
    lua.push_host_function(plugin, astral_lua_type_warning);

    lua.push_host_function(plugin, astral_lua_note_call);

    host::call(plugin, 3, 0, "type checks")
}
