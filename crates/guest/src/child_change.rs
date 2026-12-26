use std::ops::Range;

use astral_wire::out::Out;
use astral_wire::tag::Op;

const EDIT_WORDS: usize = 3;
const LONGEST_TABLE: usize = 1 << 20;

/// Keeps some children, drops the next ones and adds others in their place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildEdit {
    pub keep: usize,
    pub drop: usize,
    pub added: Vec<i32>,
}

fn shared<'a>(
    before: impl Iterator<Item = &'a i32>,
    after: impl Iterator<Item = &'a i32>,
) -> usize {
    before
        .zip(after)
        .take_while(|(left, right)| left == right)
        .count()
}

/// How many children the rest of both lists share in order, from every pair of positions.
struct Common {
    lengths: Vec<u32>,
    width: usize,
}

impl Common {
    fn of(before: &[i32], after: &[i32]) -> Common {
        let width = after.len() + 1;
        let mut lengths = vec![0; width * (before.len() + 1)];

        for left in (0..before.len()).rev() {
            for right in (0..after.len()).rev() {
                lengths[left * width + right] = if before[left] == after[right] {
                    lengths[(left + 1) * width + right + 1] + 1
                } else {
                    lengths[(left + 1) * width + right].max(lengths[left * width + right + 1])
                };
            }
        }

        Common { lengths, width }
    }

    fn drops_first(&self, left: usize, right: usize) -> bool {
        self.lengths[(left + 1) * self.width + right] >= self.lengths[left * self.width + right + 1]
    }
}

fn differing(before: &[i32], after: &[i32]) -> (Range<usize>, Range<usize>) {
    let start = shared(before.iter(), after.iter());
    let end = shared(before[start..].iter().rev(), after[start..].iter().rev());

    (start..before.len() - end, start..after.len() - end)
}

fn edits(before: &[i32], after: &[i32]) -> Vec<ChildEdit> {
    let (old, new) = differing(before, after);
    let mut keep = old.start;
    let (before, after) = (&before[old], &after[new]);

    if before.len().saturating_mul(after.len()) > LONGEST_TABLE {
        return vec![ChildEdit {
            keep,
            drop: before.len(),
            added: after.to_vec(),
        }];
    }

    let common = Common::of(before, after);
    let mut found: Vec<ChildEdit> = Vec::new();
    let mut is_open = false;
    let (mut left, mut right) = (0, 0);

    while left < before.len() || right < after.len() {
        if left < before.len() && right < after.len() && before[left] == after[right] {
            keep += 1;
            left += 1;
            right += 1;
            is_open = false;
            continue;
        }

        if !is_open {
            found.push(ChildEdit {
                keep: std::mem::take(&mut keep),
                drop: 0,
                added: Vec::new(),
            });
            is_open = true;
        }

        let Some(edit) = found.last_mut() else {
            break;
        };

        if right >= after.len() || (left < before.len() && common.drops_first(left, right)) {
            edit.drop += 1;
            left += 1;
        } else {
            edit.added.push(after[right]);
            right += 1;
        }
    }

    found
}

/// The edits Discord sends for a changed list of children, or nothing when it sends the whole list, which it does
/// unless the edits take fewer words. Recorded updates follow this 1,853 times out of 1,855.
pub fn child_edits(before: &[i32], after: &[i32]) -> Option<Vec<ChildEdit>> {
    let edits = edits(before, after);
    let words: usize = edits.iter().map(|edit| EDIT_WORDS + edit.added.len()).sum();

    (!edits.is_empty() && words < after.len()).then_some(edits)
}

fn put_count(out: &mut Out, count: usize) {
    out.put32(u32::try_from(count).unwrap_or(u32::MAX));
}

pub fn put_child_change(out: &mut Out, parent: i32, before: &[i32], after: &[i32], whole: bool) {
    let Some(edits) = child_edits(before, after).filter(|_| !whole) else {
        out.put_children(parent, after);
        return;
    };

    out.put_op(Op::EditChildren);
    out.put(&parent.to_le_bytes());
    put_count(out, edits.len());

    for edit in edits {
        put_count(out, edit.keep);
        put_count(out, edit.drop);
        put_count(out, edit.added.len());

        for child in edit.added {
            out.put(&child.to_le_bytes());
        }
    }
}
