use std::collections::BTreeMap;

use astral_text::{Label, Measure, PieceKind, Run, measured, wrap};

const LINE_WIDTHS: [f64; 2] = [180.0, 260.0];

fn ten_per_character(text: &str, _run: &Run) -> f64 {
    text.chars().count() as f64 * 10.0
}

struct Reader<'a> {
    words: &'a [String],
}

impl Measure for Reader<'_> {
    fn width(&mut self, text: &str, _label: &Label, run: &Run) -> f64 {
        ten_per_character(text, run)
    }

    fn word_ends(&mut self, text: &str) -> Vec<usize> {
        assert_eq!(text, self.words.concat());

        self.words
            .iter()
            .scan(0, |end, word| {
                *end += word.len();
                Some(*end)
            })
            .collect()
    }
}

fn label_of(text: &str) -> Label {
    Label {
        runs: vec![Run::plain(text)],
        size: 16.0,
        weight: 400.0,
        line_height: None,
        max_lines: None,
        indent: 0.0,
        align: "left".to_owned(),
    }
}

fn sentences() -> impl Iterator<Item = Vec<String>> {
    toml::from_str::<BTreeMap<String, Vec<String>>>(include_str!("unspaced.toml"))
        .expect("sentences")
        .into_values()
        .flatten()
        .map(|sentence| sentence.split('|').map(str::to_owned).collect())
}

#[test]
fn words_written_without_spaces_are_kept_as_the_browser_finds_them() {
    for words in sentences() {
        let found: Vec<f64> = measured(&label_of(&words.concat()), &mut Reader { words: &words })
            .pieces
            .into_iter()
            .filter(|(kind, ..)| *kind == PieceKind::Word)
            .map(|(_, width, _)| width)
            .collect();
        let expected: Vec<f64> = words
            .iter()
            .map(|word| word.chars().count() as f64 * 10.0)
            .collect();

        assert_eq!(found, expected, "{}", words.join("|"));
    }
}

#[test]
fn a_line_never_ends_inside_a_word() {
    for words in sentences() {
        let mut ends = vec![String::new()];

        for word in &words {
            ends.push(format!("{}{word}", ends[ends.len() - 1]));
        }

        for width in LINE_WIDTHS {
            let mut read = String::new();

            for line in wrap(
                &label_of(&words.concat()),
                width,
                &mut Reader { words: &words },
            ) {
                for piece in line.pieces {
                    read.push_str(&piece.text);
                }

                assert!(ends.contains(&read), "{read} at {width}");
            }
        }
    }
}

#[test]
fn a_script_with_spaces_keeps_its_breaks_beside_one_without() {
    let pieces = measured(&label_of("ok วันนี้ 2026!"), &mut ten_per_character).pieces;
    let widths: Vec<f64> = pieces.iter().map(|(_, width, _)| *width).collect();

    assert_eq!(widths, [20.0, 10.0, 30.0, 30.0, 10.0, 50.0]);
}

#[test]
fn thai_words_are_found_without_a_browser() {
    let widths: Vec<f64> = measured(&label_of("สวัสดีตอนเช้าทุกคน"), &mut ten_per_character)
        .pieces
        .iter()
        .map(|(_, width, _)| *width)
        .collect();

    assert_eq!(widths, [60.0, 30.0, 40.0, 30.0, 20.0]);
}
