use std::ffi::CStr;
use std::path::PathBuf;

use astral_lua::api::{self as lua, CFunction, LuaState};
use astral_lua::codecs::{
    bigint::open_bigint, buffer::open_buffer, canvas::open_canvas, crypto::open_crypto,
    open_base32, open_base58, open_base64, url::open_url, xml::open_xml,
};

const LIBRARIES: [(&CStr, CFunction); 13] = [
    (c"_G", lua::luaopen_base),
    (c"table", lua::luaopen_table),
    (c"string", lua::luaopen_string),
    (c"math", lua::luaopen_math),
    (c"base64", open_base64),
    (c"base32", open_base32),
    (c"base58", open_base58),
    (c"crypto", open_crypto),
    (c"url", open_url),
    (c"xml", open_xml),
    (c"bigint", open_bigint),
    (c"buffer", open_buffer),
    (c"canvas", open_canvas),
];

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/recorded")
}

fn read(name: &str) -> String {
    let path = folder().join(name);

    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn run(script: &str) -> String {
    let state: *mut LuaState = unsafe { lua::luaL_newstate() };

    for (name, open) in LIBRARIES {
        unsafe {
            lua::luaL_requiref(state, name.as_ptr(), open, 1);
            lua::lua_settop(state, 0);
        }
    }

    let status = unsafe {
        match lua::luaL_loadbufferx(
            state,
            script.as_ptr().cast(),
            script.len(),
            c"=recorded".as_ptr(),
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
    assert_eq!(status, lua::OK, "{message}");

    message
}

fn differing(expected: &str, actual: &str) -> Vec<String> {
    let topics = |text: &str| -> Vec<(String, String)> {
        text.lines()
            .filter_map(|line| line.split_once(" = "))
            .map(|(topic, hash)| (topic.to_owned(), hash.to_owned()))
            .collect()
    };
    let (expected, actual) = (topics(expected), topics(actual));
    assert_eq!(expected.len(), actual.len(), "topics changed");

    expected
        .into_iter()
        .zip(actual)
        .filter(|(left, right)| left != right)
        .map(|((topic, _), _)| topic)
        .collect()
}

fn matches_recording(name: &str) {
    let script = format!("{}{}", read("shared.pluto"), read(&format!("{name}.pluto")));
    let actual = run(&script);
    let expected = read(&format!("{name}.expected"));

    assert_eq!(differing(&expected, &actual), Vec::<String>::new());
}

#[test]
fn codecs_match_c_pluto() {
    matches_recording("codecs");
}

#[test]
fn crypto_matches_c_pluto() {
    matches_recording("crypto");
}

#[test]
fn urls_match_c_pluto() {
    matches_recording("url");
}

#[test]
fn xml_matches_c_pluto() {
    matches_recording("xml");
}

#[test]
fn big_integers_match_c_pluto() {
    matches_recording("bigint");
}

#[test]
fn canvases_match_c_pluto() {
    matches_recording("canvas");
}

#[test]
fn buffers_match_c_pluto() {
    matches_recording("buffer");
}

#[test]
fn data_compressed_by_c_pluto_still_opens() {
    assert_eq!(run(&read("opens.pluto")), "ok");
}

#[test]
fn compressing_and_opening_gives_the_same_data_back() {
    let script = format!("{}{}", read("shared.pluto"), read("compress.pluto"));

    assert_eq!(run(&script), "ok");
}

#[test]
fn known_encodings() {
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
