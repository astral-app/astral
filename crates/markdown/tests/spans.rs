use astral_markdown::{SpanStyle, spans};
use serde::Deserialize;

#[derive(Deserialize)]
struct Table {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    text: String,
    spans: Vec<String>,
}

fn described(text: &str) -> Vec<String> {
    spans(text)
        .into_iter()
        .map(|span| {
            let style = serde_json::to_value(span.style).expect("style");

            format!(
                "{} {}",
                style.as_str().expect("a style's name"),
                &text[span.start..span.start + span.length]
            )
        })
        .collect()
}

#[test]
fn every_mark_and_styled_stretch_is_found_where_it_stands() {
    let table: Table = toml::from_str(include_str!("spans.toml")).expect("the table of texts");

    for case in table.cases {
        assert_eq!(described(&case.text), case.spans, "{}", case.text);
    }
}

#[test]
fn an_emoji_says_which_one_it_is() {
    let found = spans("**hi** <a:wave:4>");
    let last = found.last().expect("the emoji");
    let emoji = last.emoji.as_ref().expect("its name and id");

    assert_eq!((last.start, last.length), (7, 10));
    assert_eq!(last.style, SpanStyle::Emoji);
    assert!(emoji.animated && emoji.name == "wave" && emoji.id == "4");
}
