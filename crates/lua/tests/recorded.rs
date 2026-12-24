use std::path::PathBuf;

use astral_lua::api::{HostFunction, Mode};

use astral_lua::codecs::{
    bigint::open_bigint, buffer::open_buffer, canvas::open_canvas, crypto::open_crypto,
    open_base32, open_base58, open_base64, url::open_url, xml::open_xml,
};

use astral_lua::handle::OwnedLua;
use astral_lua::libraries;

const LIBRARIES: [(&str, HostFunction); 9] = [
    ("base64", open_base64),
    ("base32", open_base32),
    ("base58", open_base58),
    ("crypto", open_crypto),
    ("url", open_url),
    ("xml", open_xml),
    ("bigint", open_bigint),
    ("buffer", open_buffer),
    ("canvas", open_canvas),
];

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/recorded")
}

fn read(name: &str) -> String {
    let path = folder().join(name);

    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn run(script: &str) -> String {
    let mut lua = OwnedLua::new();
    lua.open_libraries(&libraries::STANDARD);
    lua.open_libraries(&LIBRARIES);
    let succeeded = lua.load(script.as_bytes(), "=recorded", Mode::Text) && lua.pcall(0, 1);
    let message = lua.display(-1);
    assert!(succeeded, "{message}");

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
fn urls_match_the_recording() {
    matches_recording("url");
}

#[test]
fn xml_matches_the_recording() {
    matches_recording("xml");
}

#[test]
fn big_integers_match_c_pluto() {
    matches_recording("bigint");
}

#[test]
fn canvases_match_the_recording() {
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
