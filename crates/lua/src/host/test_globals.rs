use crate::api::{self as lua, HostFunction, Outcome};
use crate::handle::Lua;
use crate::host::api::{decode_json, encode_json, mark_json_array};
use crate::host::regex;

pub fn desugar(lua: &mut Lua) -> Outcome {
    let desugared = crate::fn_keyword::desugar(lua.bytes(1).unwrap_or_default()).into_owned();
    lua.push_bytes(&desugared);

    Ok(1)
}

pub fn with_values(lua: &mut Lua) -> Outcome {
    let source = lua.text(1).unwrap_or_default();
    lua.push_str(&astral_lint::assert_values::with_values(&source));
    lua.push_str(astral_lint::assert_values::RUNTIME);

    Ok(2)
}

const REGEX: [(&str, HostFunction); 5] = [
    ("new", regex::new),
    ("match", regex::match_text),
    ("search", regex::search),
    ("replace", regex::replace),
    ("substitute", regex::substitute_text),
];

const JSON: [(&str, HostFunction); 3] = [
    ("decode", decode_json),
    ("encode", encode_json),
    ("array", mark_json_array),
];

fn push_functions(lua: &mut Lua, functions: &[(&str, HostFunction)]) {
    lua.new_table();

    for (name, function) in functions {
        lua.push_function(*function);
        lua.set_field(-2, name);
    }
}

fn install_regex(lua: &mut Lua) {
    push_functions(lua, &REGEX);
    lua.push_value(-1);
    lua.set_field(-2, "__index");
    lua.push_value(-1);
    lua.set_field(lua::REGISTRYINDEX, regex::REGISTRY_KEY);
    lua.set_global("regex");
}

pub fn install(lua: &mut Lua) {
    install_regex(lua);
    push_functions(lua, &JSON);
    lua.set_global("json");
    lua.push_function(desugar);
    lua.set_global("native_desugar");
    lua.push_function(with_values);
    lua.set_global("native_with_values");
}
