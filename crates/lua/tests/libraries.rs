use std::ffi::CStr;

use astral_lua::api::{self as lua, CFunction, LuaState};
use astral_lua::codecs::{
    bigint::open_bigint, buffer::open_buffer, canvas::open_canvas, url::open_url, xml::open_xml,
};

const LIBRARIES: [(&CStr, CFunction); 14] = [
    (c"_G", lua::luaopen_base),
    (c"table", lua::luaopen_table),
    (c"string", lua::luaopen_string),
    (c"math", lua::luaopen_math),
    (c"curl", lua::luaopen_url),
    (c"cxml", lua::luaopen_xml),
    (c"cbigint", lua::luaopen_bigint),
    (c"cbuffer", lua::luaopen_buffer),
    (c"rurl", open_url),
    (c"rxml", open_xml),
    (c"rbigint", open_bigint),
    (c"rbuffer", open_buffer),
    (c"ccanvas", lua::luaopen_canvas),
    (c"rcanvas", open_canvas),
];

const SHARED: &str = r##"
require = |name| -> _G["c" .. name:gsub("pluto:", "")]
math.randomseed(1886)
local fn show(value)
    if type(value) == "table" then
        local keys = {}
        for key in pairs(value) do keys[#keys + 1] = key end
        table.sort(keys, |a, b| -> tostring(a) < tostring(b))
        local out = {}
        for _, key in ipairs(keys) do out[#out + 1] = tostring(key) .. "=" .. show(value[key]) end
        return "{" .. table.concat(out, ",") .. "}"
    end
    return type(value) == "string" ? string.format("%q", value) : tostring(value)
end
local fn same(label, c, r)
    c, r = show(c), show(r)
    if c != r then error(label .. "\n   c " .. c:sub(1, 400) .. "\nrust " .. r:sub(1, 400)) end
end
local fn from(pieces, most)
    local out = {}
    for i = 1, math.random(0, most) do out[i] = pieces[math.random(1, #pieces)] end
    return table.concat(out)
end
"##;

const URL: &str = r##"
local pieces = { "http", "https", ":", "//", "/", "?", "#", "@", "user", "pw", "a.b", "8080", "443", "%20", "%4", "%zz", "%", "=", "&", "~", "\xff", " " }
for round = 1, 4000 do
    local text = from(pieces, 12)
    same("encode " .. text, curl.encode(text), rurl.encode(text))
    same("decode " .. text, curl.decode(text), rurl.decode(text))
    local address = text:gsub("@", "") .. "."
    local readable, parsed = pcall(curl.parse, address)
    if readable then same("parse " .. address, parsed, rurl.parse(address)) end
end
return "ok"
"##;

const XML: &str = r##"
local fn both(label, name, ...)
    local cok, c = pcall(cxml[name], ...)
    local rok, r = pcall(rxml[name], ...)
    same(label, cok, rok)
    if cok then same(label, c, r) end
end
for _, mode in ipairs({ "xml", "lax", "html" }) do
    for _, text in ipairs({
        "<a/>", "<a></a>", "<a b='1' c=\"2\">x</a>", "<a><b>1</b><b>2</b> tail </a>",
        "<?xml version='1.0'?><root><x y='z'/></root>", "<!DOCTYPE html><html><br>hi<img src=a ></html>",
        "<a>&amp;&lt;&gt;&#34;&quot;</a>", "<a><![CDATA[<b>&</b>]]></a>", "<a>x<![CDATA[y]]>z</a>",
        "<a></b></a>", "<a><b></a>", "plain", "<a>1</a><b>2</b>", "<a disabled>x</a>", "<a b=c >x</a>", "",
    }) do
        both(mode .. " " .. text, "decode", text, mode)
    end
end
local names = { "a", "bc", "d1" }
local fn node(depth)
    local out = { tag = names[math.random(1, 3)] }
    if math.random(1, 2) == 1 then out.attributes = { [names[math.random(1, 3)]] = from({ "x", "y z", "'" }, 3) } end
    out.children = {}
    for i = 1, math.random(0, depth) do
        out.children[i] = math.random(1, 3) == 1 and "t" .. from({ "&", "<", ">", "w" }, 4) or node(depth - 1)
    end
    return out
end
for round = 1, 1500 do
    local tree = node(3)
    both("encode", "encode", tree)
    both("pretty", "encode", tree, true)
    both("round trip", "decode", cxml.encode(tree))
end
same("child", cxml.decode("<a><b>1</b></a>").b, rxml.decode("<a><b>1</b></a>").b)
return "ok"
"##;

const BIGINT: &str = r##"
local fn digits(most)
    local text = from({ "0", "1", "2", "3", "4", "5", "6", "7", "8", "9" }, most) .. math.random(1, 9)
    return math.random(1, 3) == 1 and "-" .. text or text
end
local fn both(label, name, left, right)
    local fn run(library)
        local results = { library[name](library.new(left), right and library.new(right)) }
        for i, value in ipairs(results) do results[i] = tostring(value) == "-0" ? "0" : tostring(value) end
        return results
    end
    same(label .. " " .. left .. " " .. (right or ""), run(cbigint), run(rbigint))
end
for round = 1, 600 do
    local left, right = digits(40), digits(math.random(1, 40))
    for _, name in ipairs({ "add", "sub", "mul", "div", "mod", "gcd", "eq", "lt", "le" }) do both(name, name, left, right) end
    for _, name in ipairs({ "abs", "hex", "binary", "bitlength", "tostring" }) do both(name, name, left) end
    both("pow", "pow", digits(6), tostring(math.random(0, 12)))
    local bytes = cbigint.export(cbigint.new(left), 24)
    same("export", bytes, rbigint.export(rbigint.new(left), 24))
    same("import", tostring(cbigint.import(bytes)), tostring(rbigint.import(bytes)))
    same("hex text", tostring(cbigint.new("0xfF" .. round)), tostring(rbigint.new("0xfF" .. round)))
    local c, r = cbigint.new(left), rbigint.new(left)
    same("operators", tostring(-c * 3 + 7 - 2), tostring(-r * 3 + 7 - 2))
end
for _, number in ipairs({ 1, 2, 3, 4, 91, 97, 561, 7919, 1000003, 2147483647, 2147483649 }) do
    same("prime " .. number, cbigint.new(number):isprobableprime(20), rbigint.new(number):isprobableprime(20))
end
return "ok"
"##;

const CANVAS: &str = r##"
local fn draw(library, width, height, seed)
    math.randomseed(seed)
    local image = library.new(width, height)
    image:fill(0x102030)
    for i = 1, width * height do
        image:set(math.random(0, width - 1), math.random(0, height - 1), math.random(0, 3) * 0x40a0ff)
    end
    return image
end
local fn pixels(image)
    local width, height = image:size()
    local out = { width, height }
    for y = 0, height - 1 do for x = 0, width - 1 do out[#out + 1] = image:get(x, y) end end
    return table.concat(out, ",")
end
for round = 1, 60 do
    local width, height = round % 9 + 1, round % 7 + 1
    local c, r = draw(ccanvas, width, height, round), draw(rcanvas, width, height, round)
    same("pixels", pixels(c), pixels(r))
    same("bmp", c:tobmp(), r:tobmp())
    same("reads bmp", pixels(ccanvas.bmp(c:tobmp())), pixels(rcanvas.bmp(c:tobmp())))
    same("reads c png", pixels(c), pixels(rcanvas.png(c:topng())))
    same("c reads png", pixels(c), pixels(ccanvas.png(r:topng())))
    same("scaled", pixels(c:mulsize(3)), pixels(r:mulsize(3)))
    same("bw", c:tobwstring(0x40a0ff), r:tobwstring(0x40a0ff))
    same("text", c:tostring(), r:tostring())
end
same("bad png", pixels(ccanvas.png("nope")), pixels(rcanvas.png("nope")))
local fn size(library, text, options) return (library.qrcode(text, options):size()) end
for _, text in ipairs({ "a", "https://astral.llc", ("x"):rep(300) }) do
    same("qr size", size(ccanvas, text, { border = 2 }), size(rcanvas, text, { border = 2 }))
end
return "ok"
"##;

const BUFFER: &str = r##"
for _, library in ipairs({ cbuffer, rbuffer }) do
    local out = library.new()
    out:append("a") out:append(12) out:append("\0z")
    assert(out:tostring() == "a12\0z" and tostring(out) == "a12\0z")
end
return "ok"
"##;

fn run(script: &str) -> Result<String, String> {
    let state: *mut LuaState = unsafe { lua::luaL_newstate() };
    let source = format!("{SHARED}{script}");

    for (name, open) in LIBRARIES {
        unsafe {
            lua::luaL_requiref(state, name.as_ptr(), open, 1);
            lua::lua_settop(state, 0);
        }
    }

    let status = unsafe {
        match lua::luaL_loadbufferx(
            state,
            source.as_ptr().cast(),
            source.len(),
            c"=libraries".as_ptr(),
            c"t".as_ptr(),
        ) {
            lua::OK => lua::lua_pcallk(state, 0, 1, 0, 0, std::ptr::null()),
            failed => failed,
        }
    };
    let mut length = 0;
    let text = unsafe { lua::luaL_tolstring(state, -1, &mut length) };
    let bytes = unsafe { std::slice::from_raw_parts(text.cast::<u8>(), length) };
    let message = String::from_utf8_lossy(bytes).into_owned();
    unsafe { lua::lua_close(state) };

    if status == lua::OK {
        Ok(message)
    } else {
        Err(message)
    }
}

fn matches(script: &str) {
    if let Err(difference) = run(script) {
        panic!("{difference}");
    }
}

#[test]
#[cfg_attr(feature = "rust-vm", ignore = "needs C Pluto to compare with")]
fn url_matches_pluto() {
    matches(URL);
}

#[test]
fn url_ending_in_a_colon_has_no_port() {
    let parts = astral_lua::codecs::url::parse(b"https://astral.llc:");

    assert_eq!((parts.host, parts.port), (&b"astral.llc"[..], 0));
}

#[test]
fn url_with_a_login_keeps_its_path() {
    let parts = astral_lua::codecs::url::parse(b"https://me:pw@astral.llc:8443/a/b?c=d#e");

    assert_eq!(parts.scheme, b"https");
    assert_eq!((parts.user, parts.pass), (&b"me"[..], &b"pw"[..]));
    assert_eq!((parts.host, parts.port), (&b"astral.llc"[..], 8443));
    assert_eq!(parts.path, b"/a/b");
    assert_eq!((parts.query, parts.fragment), (&b"c=d"[..], &b"e"[..]));
}

#[test]
#[cfg_attr(feature = "rust-vm", ignore = "needs C Pluto to compare with")]
fn xml_matches_pluto() {
    matches(XML);
}

#[test]
#[cfg_attr(feature = "rust-vm", ignore = "needs C Pluto to compare with")]
fn bigint_matches_pluto() {
    matches(BIGINT);
}

#[test]
#[cfg_attr(feature = "rust-vm", ignore = "needs C Pluto to compare with")]
fn canvas_matches_pluto() {
    matches(CANVAS);
}

#[test]
#[cfg_attr(feature = "rust-vm", ignore = "needs C Pluto to compare with")]
fn buffer_matches_pluto() {
    matches(BUFFER);
}
