use astral_text::{
    Emoji, Label, Line, Picture, PieceKind, Run, Shaper, css_font_in, measured, wrap, wrap_aligned,
};

fn ten_per_character(text: &str, _run: &Run) -> f64 {
    text.chars().count() as f64 * 10.0
}

fn label_of(runs: Vec<Run>, max_lines: Option<f64>) -> Label {
    Label {
        runs,
        size: 16.0,
        weight: 400.0,
        line_height: None,
        max_lines,
        indent: 0.0,
        align: "left".to_owned(),
    }
}

fn texts(lines: &[Line]) -> Vec<String> {
    lines
        .iter()
        .map(|line| {
            line.pieces
                .iter()
                .map(|piece| piece.text.as_str())
                .collect()
        })
        .collect()
}

fn wrapped(text: &str, width: f64) -> Vec<String> {
    texts(&wrap(
        &label_of(vec![Run::plain(text)], None),
        width,
        &mut ten_per_character,
    ))
}

fn emoji() -> Run {
    Run {
        emoji: Some(Emoji {
            size: 48.0,
            width: 52.0,
        }),
        ..Run::plain("🔥")
    }
}

#[test]
fn breaks_a_link_after_a_slash_and_a_word_after_its_hyphen() {
    assert_eq!(
        wrapped("see https://a.b/0xQ", 160.0),
        ["see https://a.b/", "0xQ"]
    );
    assert_eq!(
        wrapped("some teen-telenovela", 160.0),
        ["some teen-", "telenovela"]
    );
}

#[test]
fn keeps_the_spaces_at_both_ends_of_a_single_line() {
    assert_eq!(wrapped(" a ", 100.0), [" a "]);
}

#[test]
fn gives_large_emoji_a_line_of_their_own_height_and_wraps_between_them() {
    let lines = wrap(
        &label_of(vec![emoji(), emoji(), emoji()], None),
        110.0,
        &mut ten_per_character,
    );
    let shapes: Vec<(usize, f64, f64)> = lines
        .iter()
        .map(|line| (line.pieces.len(), line.width, line.height))
        .collect();

    assert_eq!(shapes, [(2, 104.0, 48.0), (1, 52.0, 48.0)]);
}

#[test]
fn breaks_between_words_and_drops_the_space_at_the_break() {
    let lines = wrap(
        &label_of(vec![Run::plain("one two three")], None),
        80.0,
        &mut ten_per_character,
    );

    assert_eq!(texts(&lines), ["one two", "three"]);
    assert_eq!(lines[0].width, 70.0);
}

#[test]
fn breaks_inside_a_word_wider_than_the_line() {
    assert_eq!(wrapped("go abcdefgh", 50.0), ["go", "abcde", "fgh"]);
}

#[test]
fn ends_in_an_ellipsis_at_the_line_limit() {
    let lines = wrap(
        &label_of(vec![Run::plain("one two three")], Some(1.0)),
        100.0,
        &mut ten_per_character,
    );

    assert_eq!(texts(&lines), ["one two t…"]);
    assert!(lines[0].pieces.last().is_some_and(|piece| piece.ending));
}

#[test]
fn keeps_runs_apart_and_honours_newlines() {
    let bold = Run {
        weight: Some(700.0),
        ..Run::plain("b")
    };

    let lines = wrap(
        &label_of(vec![Run::plain("a "), bold, Run::plain("\nc")], None),
        200.0,
        &mut ten_per_character,
    );
    let first: Vec<(&str, f64, usize)> = lines[0]
        .pieces
        .iter()
        .map(|piece| (piece.text.as_str(), piece.x, piece.run))
        .collect();

    assert_eq!(lines.len(), 2);
    assert_eq!(first, [("a ", 0.0, 0), ("b", 20.0, 1)]);
    assert_eq!(lines[1].pieces[0].text, "c");
}

#[test]
fn indents_the_first_line_and_grows_a_line_with_its_picture() {
    let picture = Run {
        image: Some(Picture { size: Some(48.0) }),
        ..Run::plain("")
    };

    let label = Label {
        indent: 30.0,
        ..label_of(vec![Run::plain("one "), picture, Run::plain(" two")], None)
    };

    let lines = wrap(&label, 100.0, &mut ten_per_character);
    let shapes: Vec<(f64, f64)> = lines
        .iter()
        .map(|line| (line.height, line.pieces[0].x))
        .collect();

    assert_eq!(shapes, [(20.0, 30.0), (48.0, 0.0)]);
    assert_eq!(
        measured(&label, &mut ten_per_character).pieces,
        [
            (PieceKind::Word, 30.0, 0.0),
            (PieceKind::Space, 10.0, 0.0),
            (PieceKind::Word, 48.0, 48.0),
            (PieceKind::Space, 10.0, 0.0),
            (PieceKind::Word, 30.0, 0.0),
        ]
    );
}

#[test]
fn keeps_the_parts_of_a_tag_chip_on_one_line() {
    let spacer = || Run {
        advance: Some(4.0),
        ..Run::plain("")
    };

    let lines = wrap(
        &label_of(
            vec![Run::plain("name "), spacer(), Run::plain("TAG"), spacer()],
            None,
        ),
        70.0,
        &mut ten_per_character,
    );
    let counts: Vec<usize> = lines.iter().map(|line| line.pieces.len()).collect();

    assert_eq!(counts, [1, 3]);
}

#[test]
fn breaks_between_ideographs_without_spaces() {
    assert_eq!(
        wrapped("日本語のテキスト", 30.0),
        ["日本語", "のテキ", "スト"]
    );
}

#[test]
fn keeps_a_no_break_space_inside_its_word() {
    assert_eq!(wrapped("ab 10\u{a0}kg", 50.0), ["ab", "10\u{a0}kg"]);
}

fn shaped(text: &str, weight: f64) -> f64 {
    let mut fallbacks = Vec::new();
    let mut shaper = Shaper::new(|text: &str, font: &str| {
        fallbacks.push((text.to_owned(), font.to_owned()));
        0.0
    });
    let label = label_of(vec![Run::plain(text)], None);
    let width = astral_text::measured(&Label { weight, ..label }, &mut shaper)
        .pieces
        .iter()
        .map(|piece| piece.1)
        .sum();

    drop(shaper);
    assert!(fallbacks.is_empty(), "{fallbacks:?}");
    width
}

#[test]
fn shapes_gg_sans_with_its_own_advances() {
    let regular = shaped("Hello world", 400.0);
    let bold = shaped("Hello world", 700.0);

    assert!((60.0..110.0).contains(&regular), "{regular}");
    assert!(bold > regular, "{bold} {regular}");
    assert!(shaped("AV", 400.0) < shaped("A", 400.0) + shaped("V", 400.0));
}

#[test]
fn measures_what_gg_sans_cannot_draw_with_the_fallback() {
    let mut asked = Vec::new();
    let mut shaper = Shaper::new(|text: &str, font: &str| {
        asked.push((text.to_owned(), font.to_owned()));
        7.0
    });
    let label = label_of(vec![Run::plain("ab漢字cd")], None);
    let lines = wrap(&label, 500.0, &mut shaper);

    drop(shaper);
    assert_eq!(texts(&lines), ["ab漢字cd"]);
    assert!(
        asked
            .iter()
            .any(|(text, font)| text == "漢" && font.contains("gg sans")),
        "{asked:?}"
    );
}

#[test]
fn measures_everything_in_a_font_pack_through_the_fallback() {
    let mut asked = Vec::new();
    let mut shaper = Shaper::new(|text: &str, font: &str| {
        asked.push((text.to_owned(), font.to_owned()));
        text.chars().count() as f64 * 10.0
    });
    shaper.set_pack(Some("astral-font-pack".to_owned()));
    let label = label_of(vec![Run::plain("Hello world")], None);
    let lines = wrap(&label, 500.0, &mut shaper);

    drop(shaper);
    assert_eq!(texts(&lines), ["Hello world"]);
    assert!(!asked.is_empty());
    assert!(
        asked
            .iter()
            .all(|(_, font)| font.contains("\"astral-font-pack\", ")),
        "{asked:?}"
    );
}

#[test]
fn code_draws_in_the_packs_code_face_and_never_its_text_face() {
    let label = label_of(vec![Run::plain("let")], None);

    let code = Run {
        monospace: true,
        ..Run::plain("let")
    };

    let font = css_font_in(&label, &code, Some("pack"));

    assert!(font.contains("\"pack-code\", 'Source Code Pro'"), "{font}");
    assert!(!font.contains("\"pack\""), "{font}");
}

#[test]
fn lines_start_where_the_label_is_aligned() {
    let left = |align: &str, right_to_left: bool| {
        let label = Label {
            align: align.to_owned(),
            ..label_of(vec![Run::plain("four")], None)
        };

        wrap_aligned(&label, 100.0, right_to_left, &mut ten_per_character)[0].left
    };

    assert_eq!(left("left", true), 0.0);
    assert_eq!(left("center", false), 30.0);
    assert_eq!(left("right", false), 60.0);
    assert_eq!(left("start", false), 0.0);
    assert_eq!(left("start", true), 60.0);
    assert_eq!(left("end", false), 60.0);
    assert_eq!(left("end", true), 0.0);
}
