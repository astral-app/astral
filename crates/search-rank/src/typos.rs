use std::collections::BTreeMap;

const SHORTEST: usize = 4;
const LONG: usize = 8;

/// How many letters must be added, removed, changed or swapped with their neighbour.
fn distance(left: &[char], right: &[char]) -> usize {
    let width = right.len() + 1;
    let mut before: Vec<usize> = vec![0; width];
    let mut last: Vec<usize> = (0..width).collect();

    for (row, letter) in left.iter().enumerate() {
        let mut now = vec![row + 1; width];

        for (column, other) in right.iter().enumerate() {
            let changed = last[column] + usize::from(letter != other);
            now[column + 1] = changed.min(last[column + 1] + 1).min(now[column] + 1);

            let swapped =
                row > 0 && column > 0 && *letter == right[column - 1] && left[row - 1] == *other;

            if swapped {
                now[column + 1] = now[column + 1].min(before[column - 1] + 1);
            }
        }

        before = std::mem::replace(&mut last, now);
    }

    last[right.len()]
}

/// Compares a typed word with a whole word and with its beginning, as people search while they type.
fn mistakes(typed: &[char], word: &[char]) -> usize {
    let whole = distance(typed, word);

    if word.len() > typed.len() {
        whole.min(distance(typed, &word[..typed.len()]))
    } else {
        whole
    }
}

/// The word someone most likely meant, when the one they typed is nowhere.
pub fn meant(typed: &str, documents: &[Vec<String>]) -> Option<String> {
    let letters: Vec<char> = typed.chars().collect();
    let allowed = match letters.len() {
        ..SHORTEST => return None,
        SHORTEST..LONG => 1,
        _ => 2,
    };
    let mut known: BTreeMap<&str, usize> = BTreeMap::new();

    for word in documents.iter().flatten() {
        if word.chars().next() == letters.first().copied() && word.chars().count() >= SHORTEST {
            *known.entry(word).or_default() += 1;
        }
    }

    known
        .into_iter()
        .filter_map(|(word, uses)| {
            let found = mistakes(&letters, &word.chars().collect::<Vec<_>>());

            (found <= allowed).then_some((found, std::cmp::Reverse(uses), word))
        })
        .min()
        .map(|(_, _, word)| word.to_owned())
}
