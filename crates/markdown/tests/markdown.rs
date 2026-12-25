use astral_markdown::{BlockKind, MentionKind, inline, parse};

fn texts(source: &str) -> Vec<(String, bool, bool, bool)> {
    inline(source)
        .into_iter()
        .map(|run| (run.text, run.style.bold, run.style.italic, run.style.code))
        .collect()
}

#[test]
fn nests_emphasis_inside_bold() {
    assert_eq!(
        texts("a **bold *both*** c"),
        vec![
            ("a ".into(), false, false, false),
            ("bold ".into(), true, false, false),
            ("both".into(), true, true, false),
            (" c".into(), false, false, false),
        ]
    );
}

#[test]
fn code_hides_markers_and_escapes_print_them() {
    assert_eq!(
        texts("`**x**` \\*y\\*"),
        vec![
            ("**x**".into(), false, false, true),
            (" *y*".into(), false, false, false)
        ]
    );
}

#[test]
fn reads_mentions_emoji_timestamps_and_links() {
    let runs = inline(
        "<@!1> <#2> <@&3> <a:wave:4> <t:1700000000:R> [site](https://astral.llc) https://x.y/z. @here",
    );
    let mentions: Vec<_> = runs
        .iter()
        .filter_map(|run| run.mention.as_ref())
        .map(|mention| (mention.kind, mention.id.clone()))
        .collect();
    assert_eq!(
        mentions,
        vec![
            (MentionKind::User, "1".to_owned()),
            (MentionKind::Channel, "2".to_owned()),
            (MentionKind::Role, "3".to_owned()),
            (MentionKind::Here, String::new()),
        ]
    );
    let emoji = runs
        .iter()
        .find_map(|run| run.emoji.as_ref())
        .expect("emoji");
    assert!(emoji.animated && emoji.name == "wave" && emoji.id == "4");
    assert_eq!(
        runs.iter()
            .find_map(|run| run.timestamp.as_ref())
            .map(|stamp| (stamp.unix, stamp.format)),
        Some((1_700_000_000, 'R'))
    );
    let links: Vec<_> = runs
        .iter()
        .filter_map(|run| run.url.clone().map(|url| (run.text.clone(), url)))
        .collect();
    assert_eq!(
        links,
        vec![
            ("site".to_owned(), "https://astral.llc".to_owned()),
            ("https://x.y/z".to_owned(), "https://x.y/z".to_owned()),
        ]
    );
}

#[test]
fn unclosed_and_spaced_markers_stay_text() {
    assert_eq!(
        texts("2 * 3 * 4 and **open"),
        vec![("2 * 3 * 4 and **open".into(), false, false, false)]
    );
    assert_eq!(
        texts("snake_case_name"),
        vec![("snake_case_name".into(), false, false, false)]
    );
    assert_eq!(
        texts("an _em_ word"),
        vec![
            ("an ".into(), false, false, false),
            ("em".into(), false, true, false),
            (" word".into(), false, false, false)
        ]
    );
}

#[test]
fn splits_lines_into_blocks() {
    let blocks = parse(
        "# Title\n-# small\n> quoted\n- one\n  - two\n3. three\nplain\nmore\n```rust\nlet x = 1;\n```\n>>> rest\nof it",
    );
    let kinds: Vec<_> = blocks
        .iter()
        .map(|block| (block.kind, block.level))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (BlockKind::Heading, 1),
            (BlockKind::Subtext, 0),
            (BlockKind::Quote, 0),
            (BlockKind::Bullet, 1),
            (BlockKind::Bullet, 2),
            (BlockKind::Ordered, 1),
            (BlockKind::Paragraph, 0),
            (BlockKind::CodeBlock, 0),
            (BlockKind::Quote, 0),
        ]
    );
    assert_eq!(blocks[5].number, Some(3));
    assert_eq!(
        blocks[6]
            .runs
            .iter()
            .map(|run| run.text.as_str())
            .collect::<String>(),
        "plain\nmore"
    );
    assert_eq!(blocks[7].language.as_deref(), Some("rust"));
    assert_eq!(blocks[7].runs[0].text, "let x = 1;");
    assert_eq!(blocks[8].runs[0].text, "rest\nof it");
}

fn links(source: &str) -> Vec<(String, String)> {
    inline(source)
        .into_iter()
        .filter_map(|run| Some((run.text, run.url?)))
        .collect()
}

fn link(text: &str, url: &str) -> (String, String) {
    (text.to_owned(), url.to_owned())
}

#[test]
fn brackets_in_links_are_read_in_pairs() {
    const ARTICLE: &str = "https://en.wikipedia.org/wiki/Foo_(bar)";

    assert_eq!(links(ARTICLE), [link(ARTICLE, ARTICLE)]);
    assert_eq!(
        links(&format!("(see {ARTICLE}).")),
        [link(ARTICLE, ARTICLE)]
    );
    assert_eq!(links("(https://a.b)"), [link("https://a.b", "https://a.b")]);
    assert_eq!(links(&format!("[x]({ARTICLE})!")), [link("x", ARTICLE)]);
    assert_eq!(
        links("[x](https://a.b/(c) d"),
        [link("x", "https://a.b/(c")]
    );
}

#[test]
fn a_link_takes_the_label_right_before_it() {
    assert_eq!(
        links("[1] see [docs](https://a.b)"),
        [link("docs", "https://a.b")]
    );
    assert_eq!(links("[a [b](https://a.b)"), [link("b", "https://a.b")]);
    assert_eq!(
        links("[see [1]](https://a.b)"),
        [link("see [1]", "https://a.b")]
    );
}
