use astral_text::{Emoji, Label, Line, Run, as_shown, isolated, wrap};

const CASES: &str = include_str!("bidi-characters.txt");
const WIDE: f64 = 100_000.0;

fn ten_per_character(text: &str, _run: &Run) -> f64 {
    text.chars().count() as f64 * 10.0
}

fn label_of(runs: Vec<Run>) -> Label {
    Label {
        runs,
        size: 16.0,
        weight: 400.0,
        line_height: None,
        max_lines: None,
        indent: 0.0,
        align: "left".to_owned(),
    }
}

fn bold(text: &str) -> Run {
    Run {
        weight: Some(700.0),
        ..Run::plain(text)
    }
}

fn lines_of(runs: Vec<Run>, width: f64) -> Vec<Line> {
    wrap(&label_of(runs), width, &mut ten_per_character)
}

fn drawn(line: &Line) -> String {
    line.pieces
        .iter()
        .map(|piece| {
            if piece.right_to_left {
                piece.text.chars().rev().collect::<String>()
            } else {
                piece.text.clone()
            }
        })
        .collect()
}

fn is_drawn(character: char) -> bool {
    !matches!(character, '\u{AD}' | '\u{200B}'..='\u{200D}' | '\u{202A}'..='\u{202E}')
}

fn cases() -> impl Iterator<Item = (Vec<char>, String)> {
    CASES
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let (characters, order) = line.split_once(';').expect("two fields");
            let characters: Vec<char> = characters
                .split(' ')
                .filter_map(|code| char::from_u32(u32::from_str_radix(code, 16).ok()?))
                .collect();
            let shown = order
                .split_whitespace()
                .map(|index| characters[index.parse::<usize>().expect("an index")])
                .collect();

            (characters, shown)
        })
}

#[test]
fn unicodes_own_examples_come_out_in_its_order() {
    let mut wrong = Vec::new();

    for (characters, shown) in cases() {
        let text: String = characters.iter().collect();
        let lines = lines_of(vec![Run::plain(&text)], WIDE);
        let order: String = drawn(&lines[0])
            .chars()
            .filter(|character| is_drawn(*character))
            .collect();

        if order != shown {
            wrong.push((text.escape_unicode().to_string(), order, shown));
        }
    }

    assert!(
        wrong.is_empty(),
        "{} wrong: {:?}",
        wrong.len(),
        wrong.first()
    );
}

#[test]
fn a_change_of_style_does_not_change_the_order() {
    for (characters, shown) in cases() {
        for middle in 1..characters.len() {
            let runs = vec![
                Run::plain(&characters[..middle].iter().collect::<String>()),
                bold(&characters[middle..].iter().collect::<String>()),
            ];
            let order: String = drawn(&lines_of(runs, WIDE)[0])
                .chars()
                .filter(|character| is_drawn(*character))
                .collect();

            assert_eq!(order, shown, "{characters:?} split at {middle}");
        }
    }
}

#[test]
fn a_hebrew_sentence_puts_a_mention_where_it_is_read() {
    let lines = lines_of(
        vec![Run::plain("שלום "), bold("@Sol"), Run::plain(" מה שלומך")],
        WIDE,
    );
    let placed: Vec<(&str, f64)> = lines[0]
        .pieces
        .iter()
        .map(|piece| (piece.text.as_str(), piece.x))
        .collect();

    assert_eq!(
        placed,
        [
            (" מה שלומך", 0.0),
            ("Sol", 90.0),
            ("@", 120.0),
            ("שלום ", 130.0),
        ]
    );
}

#[test]
fn an_emoji_keeps_its_size_between_arabic_words() {
    let emoji = Run {
        emoji: Some(Emoji {
            size: 20.0,
            width: 24.0,
        }),
        ..Run::plain("🔥")
    };

    let lines = lines_of(vec![Run::plain("مرحبا "), emoji, Run::plain(" بك")], WIDE);
    let pieces = &lines[0].pieces;

    assert_eq!(pieces[0].text, " بك");
    assert_eq!((pieces[1].text.as_str(), pieces[1].width), ("🔥", 24.0));
    assert_eq!(pieces[2].x, 54.0);
    assert_eq!(lines[0].width, 114.0);
}

#[test]
fn each_line_is_ordered_for_itself() {
    let lines = lines_of(vec![Run::plain("אחת two שלוש four")], 80.0);
    let shown: Vec<String> = lines.iter().map(drawn).collect();

    assert_eq!(shown, ["two תחא", "שולש", "four"]);
}

#[test]
fn a_cut_line_ends_where_it_is_read_to() {
    let label = Label {
        max_lines: Some(1.0),
        ..label_of(vec![Run::plain("אחת שתיים שלוש")])
    };

    let lines = wrap(&label, 80.0, &mut ten_per_character);

    assert_eq!(lines[0].pieces[0].text, "…");
    assert!(lines[0].pieces[1].right_to_left);
}

#[test]
fn a_line_without_right_to_left_words_stays_as_it_was() {
    let lines = lines_of(vec![Run::plain("one two")], WIDE);

    assert_eq!(lines[0].pieces.len(), 1);
    assert!(!lines[0].pieces[0].right_to_left);
}

#[test]
fn an_isolated_name_keeps_the_number_after_it() {
    let name = "פיצה סגולה";
    let turned = "הלוגס הציפ";

    assert_eq!(
        as_shown(&format!("See {name} - 5 reviews")),
        format!("See 5 - {turned} reviews")
    );
    assert_eq!(
        as_shown(&format!("See {} - 5 reviews", isolated(name))),
        format!("See \u{2068}{turned}\u{2069} - 5 reviews")
    );
}
