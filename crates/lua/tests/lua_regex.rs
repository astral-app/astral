use astral_lua::host::regex::{Compiled, compile, rewritten};
use std::time::{Duration, Instant};

fn substitute(compiled: &Compiled, text: &str, replacement: &str, expand: bool) -> String {
    rewritten(compiled, text, replacement, expand).unwrap()
}

#[test]
fn patterns_take_javascript_form() {
    let weights = compile("/(\\d+)kg/g").unwrap();
    assert_eq!(
        substitute(&weights, "5kg and 10kg", "$1 kilos", true),
        "5 kilos and 10 kilos"
    );
    let first = compile("/o+/").unwrap();
    assert_eq!(substitute(&first, "foo boo", "0", true), "f0 boo");
    let shout = compile("/HELLO/gi").unwrap();
    assert_eq!(
        substitute(&shout, "hello Hello", "<$&>", true),
        "<hello> <Hello>"
    );
    let bare = compile("cat").unwrap();
    assert_eq!(substitute(&bare, "cat cat", "dog", false), "dog cat");
    let named = compile("/(?<unit>kg)/g").unwrap();
    assert_eq!(substitute(&named, "5kg", "[$<unit>] $$", true), "5[kg] $");
    assert_eq!(substitute(&weights, "5kg", "$1a", true), "5a");
}

#[test]
fn literal_replacements_keep_dollars() {
    let weights = compile("/(\\d+)kg/g").unwrap();
    assert_eq!(substitute(&weights, "5kg", "$1", false), "$1");
}

#[test]
fn every_kind_of_group_is_put_in() {
    let mail = compile("/(?<name>\\w)@(\\w)/").unwrap();
    assert_eq!(
        substitute(&mail, "a@b!", "$1$2a $& $$ $<name> $<none>$9 $", true),
        "aba a@b $ a  $!"
    );
}

#[test]
fn a_result_that_would_be_too_long_is_never_built() {
    let text = "a".repeat(1 << 20);

    for (pattern, replacement) in [
        ("/a/g", "b".repeat(1 << 20)),
        ("/a+/g", "$&".repeat(1 << 19)),
        ("/a/g", "$&".repeat(1 << 19)),
    ] {
        let compiled = compile(pattern).unwrap();
        let outcome = rewritten(&compiled, &text, &replacement, true);
        assert_eq!(outcome, Err("regex: result exceeds 4 MiB".to_owned()));
    }
}

#[test]
fn broken_patterns_fail_instead_of_hanging() {
    assert!(compile("/(/").is_err());
    assert!(compile("/(?=lookahead)/").is_err());
    assert!(compile("/a/x").is_err());
    assert!(compile(&"a".repeat(4096)).is_err());
}

#[test]
fn nested_quantifiers_match_in_linear_time() {
    let started = Instant::now();
    let nested = compile("/(a+)+$/").unwrap();
    let text = format!("{}b", "a".repeat(100_000));
    assert_eq!(substitute(&nested, &text, "x", true), text);
    assert!(started.elapsed() < Duration::from_secs(2));
}
