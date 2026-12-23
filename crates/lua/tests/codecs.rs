use std::ffi::CStr;

use astral_lua::api::{self as lua, CFunction, LuaState};

const LIBRARIES: [(&CStr, CFunction); 10] = [
    (c"_G", lua::luaopen_base),
    (c"table", lua::luaopen_table),
    (c"string", lua::luaopen_string),
    (c"math", lua::luaopen_math),
    (c"c64", lua::luaopen_base64),
    (c"c32", lua::luaopen_base32),
    (c"c58", lua::luaopen_base58),
    (c"r64", astral_lua::codecs::open_base64),
    (c"r32", astral_lua::codecs::open_base32),
    (c"r58", astral_lua::codecs::open_base58),
];

const DIFFERENTIAL: &str = r#"
math.randomseed(1886)
local ALPHA64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/-_=!"
local ALPHA32 = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567=a1"
local ALPHA58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz0OIl"
local fn bytes(length)
    local out = {}
    for i = 1, length do
        out[i] = string.char(math.random(0, 255))
    end
    return table.concat(out)
end
local fn from(alphabet, length)
    local out = {}
    for i = 1, length do
        local at = math.random(1, #alphabet)
        out[i] = alphabet:sub(at, at)
    end
    return table.concat(out)
end
local fn same(label, input, c, r)
    if c != r then
        error(label .. " differs for " .. string.format("%q", input) .. ": c " .. string.format("%q", c) .. " rust " .. string.format("%q", r))
    end
end
local cases = 0
for round = 1, 3000 do
    local length = math.random(0, 40)
    local data = bytes(length)
    if round % 7 == 0 then data = "\0\0" .. data end
    same("base64.encode", data, c64.encode(data), r64.encode(data))
    same("base64.encode nopad", data, c64.encode(data, false), r64.encode(data, false))
    same("base64.urlencode", data, c64.urlencode(data), r64.urlencode(data))
    same("base64.urlencode pad", data, c64.urlencode(data, true), r64.urlencode(data, true))
    local text = from(ALPHA64, length)
    same("base64.decode", text, c64.decode(text), r64.decode(text))
    same("base64.urldecode", text, c64.urldecode(text), r64.urldecode(text))
    same("base32.encode", data, c32.encode(data), r32.encode(data))
    same("base32.encode nopad", data, c32.encode(data, false), r32.encode(data, false))
    local text32 = from(ALPHA32, length)
    same("base32.decode", text32, c32.decode(text32), r32.decode(text32))
    same("base32.roundtrip", data, c32.decode(c32.encode(data)), r32.decode(r32.encode(data)))
    same("base58.encode", data, c58.encode(data), r58.encode(data))
    same("base58.encode pad", data, c58.encode(data, true), r58.encode(data, true))
    local text58 = from(ALPHA58, math.random(0, 30))
    same("base58.decode", text58, c58.decode(text58), r58.decode(text58))
    cases += 1
end
same("base64 number", 12345, c64.encode(12345), r64.encode(12345))
return cases
"#;

fn run(script: &str) -> Result<String, String> {
    let state: *mut LuaState = unsafe { lua::luaL_newstate() };
    for (name, open) in LIBRARIES {
        unsafe {
            lua::luaL_requiref(state, name.as_ptr(), open, 1);
            lua::lua_settop(state, 0);
        }
    }
    unsafe {
        astral_lua::table_metatable::pin(state);
    }
    let status = unsafe {
        let status = lua::luaL_loadbufferx(
            state,
            script.as_ptr().cast(),
            script.len(),
            c"=codecs".as_ptr(),
            c"t".as_ptr(),
        );
        if status == lua::OK {
            lua::lua_pcallk(state, 0, 1, 0, 0, std::ptr::null())
        } else {
            status
        }
    };
    let mut length = 0;
    let text = unsafe { lua::luaL_tolstring(state, -1, &mut length) };
    let message =
        String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(text.cast::<u8>(), length) })
            .into_owned();
    unsafe { lua::lua_close(state) };
    if status == lua::OK {
        Ok(message)
    } else {
        Err(message)
    }
}

#[test]
#[cfg_attr(feature = "rust-vm", ignore = "needs C Pluto to compare with")]
fn rust_codecs_match_pluto() {
    assert_eq!(run(DIFFERENTIAL), Ok("3000".to_owned()));
}

#[test]
fn known_vectors() {
    assert_eq!(
        astral_lua::codecs::base64::encode(b"hello", true),
        b"aGVsbG8="
    );
    assert_eq!(astral_lua::codecs::base64::decode(b"aGVsbG8="), b"hello");
    assert_eq!(
        astral_lua::codecs::base32::encode(b"hello", true),
        b"NBSWY3DP"
    );
    assert_eq!(astral_lua::codecs::base58::encode(b"hello"), b"Cn8eVZg");
}
