use std::collections::HashSet;

use astral_wire::format::{Span, child, edited_children, scan};
use astral_wire::out::WIRE_VERSION;
use astral_wire::tag::Op;

/// Cuts a batch into the smallest batches Discord could have sent instead. New views arrive together with the change
/// that puts them on the screen, and removed ones together with the change to their parent.
pub fn pieces(batch: &[u8]) -> Vec<Vec<u8>> {
    let mut spans = vec![Span::default(); batch.len()];
    let used = scan(batch, &mut spans).unwrap_or_default();
    let mut found = Vec::new();
    let mut waiting = HashSet::new();
    let mut piece = vec![WIRE_VERSION];

    for span in &spans[..used] {
        piece.extend_from_slice(&batch[span.start..span.end]);

        match Op::parse(span.op) {
            Some(Op::Create) => {
                waiting.insert(span.id);
            }
            Some(Op::SetRoot) => {
                waiting.remove(&span.id);
            }
            Some(Op::SetChildren) => {
                for index in 0..span.child_count {
                    waiting.remove(&child(batch, span, index));
                }
            }
            Some(Op::EditChildren) => {
                for added in edited_children(batch, span) {
                    waiting.remove(&added);
                }
            }
            _ => {}
        }

        if waiting.is_empty() && span.op != Op::Remove as u8 {
            found.push(std::mem::replace(&mut piece, vec![WIRE_VERSION]));
        }
    }

    if piece.len() > 1 {
        found.push(piece);
    }

    found
}
