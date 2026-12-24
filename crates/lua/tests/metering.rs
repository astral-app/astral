use astral_lua::api::Mode;
use astral_lua::host::regex;
use astral_lua::host::{BUDGET_SLICES, MEMORY_LIMIT, SLICE_INSTRUCTIONS};
use astral_lua::sandbox::Sandbox;

const PLACE: &str = "metering:1:";
const BUDGET: &str = "exceeded its instruction budget";
const MEMORY: &str = "not enough memory";

fn run(source: &str) -> Result<i64, String> {
    let mut sandbox = Sandbox::new(MEMORY_LIMIT, BUDGET_SLICES, SLICE_INSTRUCTIONS);
    let lua = sandbox.lua();
    lua.push_function(|lua| Ok(i32::from(lua.to_json(1, 0).is_none())));
    lua.set_global("read_json");
    lua.push_function(regex::replace);
    lua.set_global("replace_regex");
    lua.push_function(regex::match_text);
    lua.set_global("match_regex");

    if let Some(error) = sandbox.load(source.as_bytes(), b"metering", Mode::Text) {
        panic!("{source}: {}", String::from_utf8_lossy(&error));
    }

    match sandbox.call(0, 0) {
        Some(error) => Err(String::from_utf8_lossy(&error).into_owned()),
        None => Ok(sandbox.spent() / i64::from(SLICE_INSTRUCTIONS)),
    }
}

#[test]
fn work_inside_host_functions_spends_the_budget() {
    for source in [
        "local s = ('a'):rep(1000000) while true do crypto.sha256(s) end",
        "local s = ('a'):rep(1000000) while true do crypto.hmac('sha256', 'k', s) end",
        "local s = ('a'):rep(1000000) while true do crypto.compress(s, 'gzip') end",
        "return base58.encode(('a'):rep(100000))",
        "return base58.decode(('a'):rep(100000))",
        "local s = ('a'):rep(1000000) while true do base64.encode(s) end",
        "local s = (' '):rep(1000000) while true do url.encode(s) end",
        "local s = '<a>' .. ('<b>c</b>'):rep(10000) .. '</a>' while true do xml.decode(s) end",
        "local node = { tag = 'a' } for i = 1, 100 do node = { tag = 'a', children = { node, node } } end xml.encode(node)",
        "local n = bigint.new(2) ^ bigint.new(500000) while true do local m = n * n % n end",
        "bigint.isprobableprime(bigint.new(2) ^ bigint.new(9941) - bigint.new(1), 25)",
        "local n = bigint.new(2) ^ bigint.new(1000000) while true do tostring(n) end",
        "local n = bigint.new(2) ^ bigint.new(400000) - bigint.new(1) bigint.gcd(n, n / bigint.new(3))",
        "local c = canvas.new(1000, 1000) while true do c:fill(0) end",
        "local c = canvas.new(1000, 1000) while true do c:topng() end",
        "while true do canvas.qrcode('hello') end",
        "local s = ('ab'):rep(100000) while true do replace_regex('/a/g', s, 'c') end",
        "local s = ('ab'):rep(100000) while true do match_regex('/(a+)+$/', s) end",
        "local node = {} for i = 1, 30 do node = { a = node, b = node } end read_json(node)",
    ] {
        let message = run(source).expect_err(source);
        assert!(
            message.starts_with(PLACE) && message.contains(BUDGET),
            "{source}: {message}"
        );
    }
}

#[test]
fn what_host_functions_hold_counts_as_memory() {
    for source in [
        "local kept = {} for i = 1, 100 do kept[i] = canvas.new(500, 500) end",
        "return canvas.new(4000, 4000)",
        "canvas.new(500, 500):mulsize(6)",
        "local kept, n = {}, bigint.new(2) ^ bigint.new(500000) for i = 1, 200 do kept[i] = n + bigint.new(i) end",
        "local kept, s = {}, ('a'):rep(1000000) for i = 1, 20 do kept[i] = buffer.new() kept[i]:append(s) end",
        "local s = crypto.compress(('a'):rep(500000), 'gzip') local kept = {} for i = 1, 18 do kept[i] = crypto.decompress(s, 'gzip') end",
    ] {
        let message = run(source).expect_err(source);
        assert!(message.contains(MEMORY), "{source}: {message}");
    }
}

#[test]
fn everyday_work_in_host_functions_stays_far_from_the_budget() {
    for source in [
        "for i = 1, 100 do crypto.sha256('message ' .. i) end",
        "base64.decode(base64.encode(('a'):rep(100000)))",
        "xml.encode(xml.decode('<a>' .. ('<b>c</b>'):rep(500) .. '</a>'))",
        "bigint.isprobableprime(bigint.new(2) ^ bigint.new(127) - bigint.new(1), 10)",
        "canvas.qrcode('https://astral.llc'):mulsize(4):topng()",
        "local list = {} for i = 1, 500 do list[i] = { id = i, name = 'name' } end read_json(list)",
        "for i = 1, 200 do replace_regex('/a/g', 'banana', 'o') end",
        "for i = 1, 100 do canvas.new(500, 500) end",
    ] {
        let slices = run(source).expect(source);
        assert!(slices <= i64::from(BUDGET_SLICES) / 4, "{source}: {slices}");
    }
}
