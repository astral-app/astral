use std::ffi::CStr;

use astral_lua::api::{self as lua, CFunction, LuaState};

const LIBRARIES: [(&CStr, CFunction); 6] = [
    (c"_G", lua::luaopen_base),
    (c"table", lua::luaopen_table),
    (c"string", lua::luaopen_string),
    (c"math", lua::luaopen_math),
    (c"ccrypto", lua::luaopen_crypto),
    (c"rcrypto", astral_lua::codecs::crypto::open_crypto),
];

const DIFFERENTIAL: &str = r#"
math.randomseed(2024)
local fn bytes(length)
    local out = {}
    for i = 1, length do
        out[i] = string.char(math.random(0, 255))
    end
    return table.concat(out)
end
local fn same(label, input, c, r)
    if c != r then
        error(label .. " differs for " .. string.format("%q", input) .. ": c " .. tostring(c) .. " rust " .. tostring(r))
    end
end
local DIGESTS = { "sha1", "sha256", "sha384", "sha512", "md5" }
local HASHES = { "fnv1", "fnv1a", "fnv1a32", "joaat", "crc32", "crc32c", "adler32", "djb2", "sdbm", "times33" }
local rounds = 0
for round = 1, 400 do
    local data = bytes(math.random(0, 300))
    for _, name in DIGESTS do
        same(name, data, ccrypto[name](data), rcrypto[name](data))
        same(name .. " binary", data, ccrypto[name](data, true), rcrypto[name](data, true))
    end
    for _, name in HASHES do
        same(name, data, ccrypto[name](data), rcrypto[name](data))
    end
    local key = bytes(math.random(0, 200))
    for _, name in { "sha1", "sha256", "sha384", "sha512" } do
        same("hmac " .. name, key, ccrypto.hmac(name, key, data), rcrypto.hmac(name, key, data))
        same("hmac binary " .. name, key, ccrypto.hmac(name, key, data, true), rcrypto.hmac(name, key, data, true))
    end
    same("crc32 seed", data, ccrypto.crc32(data, 77), rcrypto.crc32(data, 77))
    rounds += 1
end
for i = 1, 200 do
    local value = rcrypto.random(3, 9)
    assert(value >= 3 and value <= 9, "random out of range")
end
assert(math.type(rcrypto.random()) == "integer")
for round = 1, 60 do
    local data = string.rep(bytes(math.random(0, 20)), math.random(0, 40)) .. bytes(math.random(0, 50))
    for _, algorithm in { "deflate", "zlib", "gzip" } do
        local from_c = ccrypto.compress(data, algorithm)
        local from_rust = rcrypto.compress(data, algorithm)
        if algorithm == "gzip" then
            local text, matched = rcrypto.decompress(from_c, "gzip")
            same("rust gunzip of c", data, text, data)
            assert(matched, "gzip checksum")
            same("c gunzip of rust", data, (ccrypto.decompress(from_rust, "gzip")), data)
        else
            local text, info = rcrypto.decompress(from_c)
            same("rust inflate of c " .. algorithm, data, text, data)
            local c_text, c_info = ccrypto.decompress(from_rust)
            same("c inflate of rust " .. algorithm, data, c_text, data)
            same("compressed_size " .. algorithm, data, info.compressed_size, #from_c)
            same("checksum_present " .. algorithm, data, info.checksum_present, c_info.checksum_present)
        end
    end
end
local ok, message = pcall(rcrypto.encrypt, "x")
assert(not ok and message:find("astral.crypto", 1, true), message)
return rounds
"#;

fn run(script: &str) -> Result<String, String> {
    let state: *mut LuaState = unsafe { lua::luaL_newstate() };
    for (name, open) in LIBRARIES {
        unsafe {
            lua::luaL_requiref(state, name.as_ptr(), open, 1);
            lua::lua_settop(state, 0);
        }
    }
    let status = unsafe {
        astral_lua::table_metatable::pin(state);
        let status = lua::luaL_loadbufferx(
            state,
            script.as_ptr().cast(),
            script.len(),
            c"=crypto".as_ptr(),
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
fn rust_crypto_matches_pluto() {
    assert_eq!(run(DIFFERENTIAL), Ok("400".to_owned()));
}
