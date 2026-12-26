//! Everything that walks a batch has to agree on where each operation ends.

use astral_guest::Tree;
use astral_wire::format::{Span, scan};
use astral_wire::out::WIRE_VERSION;
use astral_wire::tag::{Op, Part, Tag};
use astral_wire::{summary, transcode};

const OPS: std::ops::RangeInclusive<u8> = Op::Create as u8..=Op::BackPlan as u8;
const LONGEST_LIST: u32 = 4;
const BATCHES: u64 = 400;
const OPS_PER_BATCH: usize = 12;

struct Dice(u64);

impl Dice {
    fn below(&mut self, limit: u32) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);

        ((self.0 >> 33) as u32) % limit
    }
}

fn number(dice: &mut Dice, out: &mut Vec<u8>) {
    out.extend(dice.below(1000).to_le_bytes());
}

fn value(dice: &mut Dice, out: &mut Vec<u8>) {
    if dice.below(2) == 0 {
        out.push(Tag::Int as u8);
        number(dice, out);
    } else {
        out.push(Tag::String as u8);
        out.extend(3_u32.to_le_bytes());
        out.extend(b"abc");
    }
}

fn write(part: Part, dice: &mut Dice, out: &mut Vec<u8>) {
    let count = dice.below(LONGEST_LIST);

    match part {
        Part::View | Part::Other | Part::Count => number(dice, out),
        Part::Optional => {
            let set = dice.below(2) as u8;
            out.push(set);

            if set == 1 {
                number(dice, out);
            }
        }
        Part::Kind => out.push(dice.below(9) as u8),
        Part::Name => {
            out.extend((count as u16).to_le_bytes());
            out.extend(std::iter::repeat_n(b'x', count as usize));
        }
        Part::Properties => {
            out.extend((count as u16).to_le_bytes());

            for property in 0..count as u16 {
                out.extend(property.to_le_bytes());
                value(dice, out);
            }
        }
        Part::Value => value(dice, out),
        Part::Ids => {
            out.extend(count.to_le_bytes());
            (0..count).for_each(|_| number(dice, out));
        }
        Part::Many(parts) => {
            out.extend(count.to_le_bytes());

            for _ in 0..count {
                parts.iter().for_each(|part| write(*part, dice, out));
            }
        }
    }
}

/// A batch of random operations, with where each one ends.
fn random_batch(seed: u64) -> (Vec<u8>, Vec<usize>) {
    let mut dice = Dice(seed);
    let mut batch = vec![WIRE_VERSION];
    let mut ends = Vec::new();

    for _ in 0..OPS_PER_BATCH {
        let byte = OPS.start() + dice.below(u32::from(*OPS.end())) as u8;
        let op = Op::parse(byte).expect("a known operation");
        batch.push(byte);
        op.layout()
            .iter()
            .for_each(|part| write(*part, &mut dice, &mut batch));
        ends.push(batch.len());
    }

    (batch, ends)
}

fn copied(batch: &[u8]) -> Option<Vec<u8>> {
    transcode::map_strings(batch, &[], &mut |_, _| None)
}

fn read_whole(batch: &[u8]) -> bool {
    summary::summarise(batch)
        .1
        .ends_with("\"complete\":true,\"overflow\":false}")
}

#[test]
fn the_layout_covers_every_operation() {
    assert_eq!(OPS.filter_map(Op::parse).count(), OPS.count());
    assert_eq!(Op::parse(OPS.end() + 1), None);
}

#[test]
fn all_walkers_find_the_same_operations() {
    for seed in 0..BATCHES {
        let (batch, ends) = random_batch(seed);
        let mut spans = [Span::default(); OPS_PER_BATCH];
        let used = scan(&batch, &mut spans).expect("scans");

        assert_eq!(
            spans[..used]
                .iter()
                .map(|span| span.end)
                .collect::<Vec<_>>(),
            ends
        );
        assert_eq!(copied(&batch).as_ref(), Some(&batch));
        assert!(read_whole(&batch), "batch {seed}");
        assert!(Tree::default().apply(&batch), "batch {seed}");
    }
}

#[test]
fn all_walkers_refuse_a_batch_that_ends_early() {
    for seed in 0..BATCHES {
        let (batch, ends) = random_batch(seed);
        let cut = batch.len() - 1;

        if ends.contains(&cut) {
            continue;
        }

        let batch = &batch[..cut];
        assert!(scan(batch, &mut [Span::default(); OPS_PER_BATCH]).is_none());
        assert_eq!(copied(batch), None);
        assert!(!read_whole(batch), "batch {seed}");
        assert!(!Tree::default().apply(batch), "batch {seed}");
    }
}
