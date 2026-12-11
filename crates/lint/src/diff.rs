use serde::Serialize;

const MAX_CELLS: usize = 4_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Same,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Line {
    pub change: Change,
    pub text: String,
}

fn line(change: Change, text: &str) -> Line {
    Line {
        change,
        text: text.to_owned(),
    }
}

fn longest_common(before: &[&str], after: &[&str]) -> Vec<Vec<u32>> {
    let mut table = vec![vec![0u32; after.len() + 1]; before.len() + 1];

    for old in (0..before.len()).rev() {
        for new in (0..after.len()).rev() {
            table[old][new] = if before[old] == after[new] {
                table[old + 1][new + 1] + 1
            } else {
                table[old + 1][new].max(table[old][new + 1])
            };
        }
    }

    table
}

fn whole_replacement(before: &[&str], after: &[&str]) -> Vec<Line> {
    before
        .iter()
        .map(|text| line(Change::Removed, text))
        .chain(after.iter().map(|text| line(Change::Added, text)))
        .collect()
}

pub fn lines(before: &str, after: &str) -> Vec<Line> {
    let before: Vec<&str> = before.lines().collect();
    let after: Vec<&str> = after.lines().collect();
    let prefix = before
        .iter()
        .zip(&after)
        .take_while(|(old, new)| old == new)
        .count();
    let suffix = before[prefix..]
        .iter()
        .rev()
        .zip(after[prefix..].iter().rev())
        .take_while(|(old, new)| old == new)
        .count();
    let old_middle = &before[prefix..before.len() - suffix];
    let new_middle = &after[prefix..after.len() - suffix];
    let mut result: Vec<Line> = before[..prefix]
        .iter()
        .map(|text| line(Change::Same, text))
        .collect();

    if old_middle.len().saturating_mul(new_middle.len()) > MAX_CELLS {
        result.extend(whole_replacement(old_middle, new_middle));
    } else {
        let table = longest_common(old_middle, new_middle);
        let (mut old, mut new) = (0, 0);

        while old < old_middle.len() || new < new_middle.len() {
            if old < old_middle.len()
                && new < new_middle.len()
                && old_middle[old] == new_middle[new]
            {
                result.push(line(Change::Same, old_middle[old]));
                old += 1;
                new += 1;
            } else if old < old_middle.len()
                && (new == new_middle.len() || table[old + 1][new] >= table[old][new + 1])
            {
                result.push(line(Change::Removed, old_middle[old]));
                old += 1;
            } else {
                result.push(line(Change::Added, new_middle[new]));
                new += 1;
            }
        }
    }

    result.extend(
        before[before.len() - suffix..]
            .iter()
            .map(|text| line(Change::Same, text)),
    );

    result
}
