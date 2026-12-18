use std::ffi::CString;
use std::time::{Duration, Instant};

use astral_lua::api as lua;
use astral_lua::handle::Lua;

const CALLS: usize = 200_000;
const WARMUP: usize = 20_000;

const WORKLOAD: &str = r#"
local cache = {}
for i = 1, 20000 do
  cache[i] = { id = tostring(1000000 + i), name = "user" .. i, roles = { "a", "b", "c" }, seen = i }
end

function call(i)
  local message = {
    id = tostring(9000000 + i),
    content = "message number " .. i .. " with some ordinary chat text in it",
    author = { id = tostring(1000000 + (i % 20000) + 1), username = "user" .. (i % 20000) },
    mentions = {},
    embeds = {},
  }
  local tags = {}
  local user = cache[(i % 20000) + 1]
  if user.seen % 3 == 0 then
    tags[#tags + 1] = { text = string.upper(user.name), color = 0x5865F2, rounded = true }
  end
  if message.content:find("ordinary", 1, true) then
    tags[#tags + 1] = { text = "chat", color = 0x3BA55C }
  end
  if i % 50 == 0 then
    cache[(i % 20000) + 1] = { id = message.author.id, name = message.author.username, roles = { "a" }, seen = i }
  end
  return tags
end
"#;

struct Mode {
    name: &'static str,
    configure: fn(*mut lua::LuaState),
}

fn incremental(_: *mut lua::LuaState) {}

fn generational(state: *mut lua::LuaState) {
    unsafe { lua::lua_gc(state, lua::GCGEN) };
}

fn incremental_short_pause(state: *mut lua::LuaState) {
    unsafe { lua::lua_gc(state, 9, 3 as core::ffi::c_int, 150 as core::ffi::c_int) };
}

fn incremental_small_steps(state: *mut lua::LuaState) {
    unsafe { lua::lua_gc(state, 9, 5 as core::ffi::c_int, 2048 as core::ffi::c_int) };
}

const MODES: [Mode; 4] = [
    Mode {
        name: "incremental (default)",
        configure: incremental,
    },
    Mode {
        name: "generational",
        configure: generational,
    },
    Mode {
        name: "incremental pause 150",
        configure: incremental_short_pause,
    },
    Mode {
        name: "incremental step 2 KB",
        configure: incremental_small_steps,
    },
];

fn fresh_state() -> *mut lua::LuaState {
    let state = unsafe { lua::luaL_newstate() };

    for (name, open) in [
        (c"_G", lua::luaopen_base as lua::CFunction),
        (c"string", lua::luaopen_string),
        (c"table", lua::luaopen_table),
    ] {
        unsafe { lua::luaL_requiref(state, name.as_ptr(), open, 1) };
        unsafe { lua::lua_settop(state, 0) };
    }

    state
}

fn load(state: *mut lua::LuaState) {
    let name = CString::new("=gc").unwrap_or_default();
    let status = unsafe {
        lua::luaL_loadbufferx(
            state,
            WORKLOAD.as_ptr().cast(),
            WORKLOAD.len(),
            name.as_ptr(),
            c"t".as_ptr(),
        )
    };
    assert_eq!(status, lua::OK, "workload failed to load");
    let mut handle = unsafe { Lua::from_raw(state) };
    assert_eq!(handle.pcall(0, 0), lua::OK, "workload failed to run");
}

fn call(handle: &mut Lua, index: usize) {
    handle.get_global(c"call");
    handle.push_integer(index as i64);
    handle.pcall(1, 1);
    handle.pop(1);
}

fn percentile(sorted: &[Duration], fraction: f64) -> Duration {
    sorted[((sorted.len() - 1) as f64 * fraction) as usize]
}

fn measure(mode: &Mode) {
    let state = fresh_state();
    (mode.configure)(state);
    load(state);
    let mut handle = unsafe { Lua::from_raw(state) };

    for index in 0..WARMUP {
        call(&mut handle, index);
    }

    let mut samples = Vec::with_capacity(CALLS);
    let started = Instant::now();

    for index in 0..CALLS {
        let begun = Instant::now();
        call(&mut handle, WARMUP + index);
        samples.push(begun.elapsed());
    }

    let total = started.elapsed();
    let heap = unsafe { lua::lua_gc(state, 3) };
    samples.sort_unstable();

    println!(
        "{:<24} total {:>7.1} ms  p50 {:>6.2} µs  p99 {:>6.2} µs  p99.9 {:>7.2} µs  max {:>8.2} µs  heap {:>6} KB",
        mode.name,
        total.as_secs_f64() * 1e3,
        percentile(&samples, 0.5).as_secs_f64() * 1e6,
        percentile(&samples, 0.99).as_secs_f64() * 1e6,
        percentile(&samples, 0.999).as_secs_f64() * 1e6,
        samples[samples.len() - 1].as_secs_f64() * 1e6,
        heap,
    );

    unsafe { lua::lua_close(state) };
}

fn main() {
    for mode in &MODES {
        measure(mode);
    }
}
