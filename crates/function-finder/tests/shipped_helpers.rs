use astral_function_finder::find;

const SHOWN_FIRST: usize = 3;
const FOUND_AT_LEAST: usize = 20;

struct Helper {
    name: &'static str,
    examples: &'static str,
    twins: &'static [&'static str],
}

const fn helper(
    name: &'static str,
    examples: &'static str,
    twins: &'static [&'static str],
) -> Helper {
    Helper {
        name,
        examples,
        twins,
    }
}

/// Functions that addons wrote by hand although a built-in one gives the same answers.
const HELPERS: [Helper; 30] = [
    helper(
        "translate::json_string",
        r#""say \"hi\"" -> "\"say \\\"hi\\\"\""
"two\nlines" -> "\"two\\nlines\"""#,
        &["astral.json.encode"],
    ),
    helper(
        "translate::json_object",
        r#"{ q = "hello" } -> "{\"q\":\"hello\"}"
{ target = "de" } -> "{\"target\":\"de\"}""#,
        &["astral.json.encode"],
    ),
    helper(
        "message-latency::snowflake_time",
        r#""175928847299117063" -> 1462015105796
"613425648685547541" -> 1566322471544"#,
        &["astral.snowflake.timestamp"],
    ),
    helper(
        "new-member-sprout::guild_created_at",
        r#""81384788765712384" -> 1439474045698
"1090370300313452634" -> 1680034937695"#,
        &["astral.snowflake.timestamp"],
    ),
    helper(
        "mark-all-as-read::snowflake_at",
        r#"1735689600000 -> "1323802873036800000"
1767225600000 -> "1456074443980800000""#,
        &["astral.snowflake.from_time"],
    ),
    helper(
        "better-ban-reasons::trim",
        r#""  spam " -> "spam"
"bad links	" -> "bad links""#,
        &["string.strip"],
    ),
    helper(
        "text-replace::trim",
        r#"" one two " -> "one two"
"three" -> "three""#,
        &["string.strip"],
    ),
    helper(
        "custom-upload-hosts::trim",
        r#""\tkey " -> "key"
" value\n" -> "value""#,
        &["string.strip"],
    ),
    helper(
        "debug::trimmed",
        r#"" · iOS 27 · " -> "iOS 27"
"· one · two" -> "one · two""#,
        &["string.strip"],
    ),
    helper(
        "debug::split",
        r#""a, b, c", ", " -> { "a", "b", "c" }
"one", ", " -> { "one" }"#,
        &["string.split"],
    ),
    helper(
        "unit-conversion::split",
        r#""1.234.567", "." -> { "1", "234", "567" }
"12,5", "," -> { "12", "5" }"#,
        &["string.split"],
    ),
    helper(
        "discord-status::contains",
        r#"{ "a", "b" }, "b" -> true
{ "a", "b" }, "c" -> false"#,
        &["astral.list.contains"],
    ),
    helper(
        "expression-tools::contains",
        r#"{ "749054660769218631" }, "749054660769218631" -> true
{}, "749054660769218631" -> false"#,
        &["astral.list.contains"],
    ),
    helper(
        "cross-mod-badges::icon_url",
        r#""68747470733a2f2f612e622f63" -> "https://a.b/c"
"68747470733a2f2f782e792f7a" -> "https://x.y/z""#,
        &["string.fromhex"],
    ),
    helper(
        "fake-nitro::encode",
        r#""a b" -> "a%20b"
"50% off" -> "50%25%20off""#,
        &["url.encode"],
    ),
    helper(
        "reviewdb::encoded",
        r#""héllo" -> "h%C3%A9llo"
"a&b=c" -> "a%26b%3Dc""#,
        &["url.encode"],
    ),
    helper(
        "fix-gif-download::unescape",
        r#""a%20b" -> "a b"
"h%C3%A9llo" -> "héllo""#,
        &["url.decode"],
    ),
    helper(
        "fix-gif-download::split",
        r#""https://tenor.com/view/cat?x=1" -> { host = "tenor.com", path = "/view/cat", query = "x=1" }
"https://klipy.com/gifs/dog?a=b" -> { host = "klipy.com", path = "/gifs/dog", query = "a=b" }"#,
        &["url.parse"],
    ),
    helper(
        "irc-colors::unsigned_modulo",
        "-1, 360 -> 15
-7046029288634856825, 360 -> 31",
        &["math.umod", "umod"],
    ),
    helper(
        "mark-all-as-read::is_id",
        r#""175928847299117063" -> true
"hello" -> false"#,
        &["astral.snowflake.is_valid"],
    ),
    helper(
        "message-logger::id_number",
        r#""175928847299117063" -> 175928847299117063
"12" -> 12"#,
        &["tonumber", "math.tointeger", "utonumber"],
    ),
    helper(
        "dashless::replace_dashes",
        r#""general-chat" -> "general chat"
"off-topic-memes" -> "off topic memes""#,
        &["string.replace", "string.gsub"],
    ),
    helper(
        "text-replace::replace_literal",
        r#""a.b.c", ".", "-" -> "a-b-c"
"1+1", "+", " plus " -> "1 plus 1""#,
        &["string.replace"],
    ),
    helper(
        "text-replace::with_newlines",
        r#""one\\ntwo" -> "one\ntwo"
"a\\nb\\nc" -> "a\nb\nc""#,
        &["string.replace", "string.gsub"],
    ),
    helper(
        "unit-conversion::grouped",
        r#""1234567", "," -> "1,234,567"
"1234", "." -> "1.234""#,
        &["string.formatint"],
    ),
    helper(
        "chat-bubbles::same",
        r#""Reply", "reply" -> true
"Reply", "copy" -> false"#,
        &["string.casefold"],
    ),
    helper(
        "custom-rpc::start_of_day",
        "astral.time.from_parts({ year = 2026, month = 3, day = 4, hour = 15 }) -> astral.time.from_parts({ year = 2026, month = 3, day = 4 })
astral.time.from_parts({ year = 2026, month = 7, day = 1, hour = 9 }) -> astral.time.from_parts({ year = 2026, month = 7, day = 1 })",
        &["astral.time.start_of"],
    ),
    helper(
        "dearrow::copy",
        r#"{ title = "a", votes = { 1, 2 } } -> { title = "a", votes = { 1, 2 } }
{} -> {}"#,
        &["table.clone"],
    ),
    helper(
        "message-colors::hex_color",
        r#""ff8800" -> 16746496
"00ff00" -> 65280"#,
        &["tonumber", "utonumber"],
    ),
    helper(
        "mark-all-as-read::count",
        r#"{ a = true, b = true } -> 2
{ x = 1 } -> 1"#,
        &["table.size"],
    ),
];

fn is_found(helper: &Helper) -> bool {
    let found = find(helper.examples).expect(helper.name);
    let first: Vec<&str> = found
        .iter()
        .take(SHOWN_FIRST)
        .map(|found| found.call.as_str())
        .collect();

    let is_found = found
        .iter()
        .take(SHOWN_FIRST)
        .any(|found| helper.twins.contains(&found.path.as_str()));

    println!(
        "{} {}: {first:?}",
        if is_found { "found " } else { "MISSED" },
        helper.name
    );

    is_found
}

#[test]
fn two_examples_find_what_addons_wrote_by_hand() {
    let found = HELPERS.iter().filter(|helper| is_found(helper)).count();

    println!("{found} of {}", HELPERS.len());
    assert!(found >= FOUND_AT_LEAST);
}
