//! Says which parts of the screen a full refresh really changed, and what smaller refresh would do.

use std::collections::BTreeSet;

use astral_core::wire::patch::SOURCE_PREFIX;
use astral_core::wire::refresh_scope::{Asked, Scope};
use serde::Serialize;

const NAMED: usize = 8;
const SHORTEST_ELEMENT: usize = 4;
const MESSAGE_PART: &str = "a message";
const UNNAMED: &str = "an unnamed part";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    Message,
    User,
    Element,
}

/// The smallest target that still covers everything that changed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Smaller {
    pub kind: TargetKind,
    pub value: String,
    pub asked: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Refreshed {
    pub asked: usize,
    pub changed: usize,
    pub named: Vec<String>,
    pub smaller: Option<Smaller>,
}

fn bare(identifier: &[u8]) -> &[u8] {
    identifier.strip_prefix(SOURCE_PREFIX).unwrap_or(identifier)
}

fn name_of(part: &Asked) -> String {
    if !part.identifier.is_empty() {
        String::from_utf8_lossy(bare(&part.identifier)).into_owned()
    } else if part.message != 0 {
        MESSAGE_PART.to_owned()
    } else {
        UNNAMED.to_owned()
    }
}

fn the_only(ids: impl Iterator<Item = u64>) -> Option<u64> {
    let ids: BTreeSet<u64> = ids.collect();

    ids.first().copied().filter(|id| ids.len() == 1 && *id != 0)
}

fn shared_start(changed: &[&Asked]) -> Option<String> {
    let (first, rest) = changed.split_first()?;
    let first = bare(&first.identifier);

    let shared = rest.iter().fold(first.len(), |length, part| {
        first[..length]
            .iter()
            .zip(bare(&part.identifier))
            .take_while(|(one, other)| one == other)
            .count()
    });

    let is_whole = rest
        .iter()
        .all(|part| bare(&part.identifier).len() == shared)
        && first.len() == shared;

    let end = if is_whole {
        shared
    } else {
        first[..shared]
            .iter()
            .rposition(|byte| b".:/-_".contains(byte))?
            + 1
    };

    (end >= SHORTEST_ELEMENT).then(|| String::from_utf8_lossy(&first[..end]).into_owned())
}

fn smaller(asked: &[Asked], changed: &[&Asked]) -> Option<Smaller> {
    let message = the_only(changed.iter().map(|part| part.message));
    let user = the_only(changed.iter().map(|part| part.user));

    let candidates = [
        message.map(|id| {
            let scope = Scope {
                messages: [id].into(),
                ..Scope::default()
            };

            (TargetKind::Message, id.to_string(), scope)
        }),
        user.map(|id| {
            let scope = Scope {
                users: [id].into(),
                ..Scope::default()
            };

            (TargetKind::User, id.to_string(), scope)
        }),
        shared_start(changed).map(|element| {
            let scope = Scope {
                elements: [element.clone().into_bytes()].into(),
                ..Scope::default()
            };

            (TargetKind::Element, element, scope)
        }),
    ];

    candidates
        .into_iter()
        .flatten()
        .filter(|(_, _, scope)| changed.iter().all(|part| scope.touches(part.part())))
        .map(|(kind, value, scope)| Smaller {
            kind,
            value,
            asked: asked
                .iter()
                .filter(|part| scope.touches(part.part()))
                .count(),
        })
        .min_by_key(|smaller| smaller.asked)
        .filter(|smaller| smaller.asked < asked.len())
}

/// Sums up what full refreshes asked, or nothing when there was none.
pub fn sum_up(asked: &[Asked]) -> Option<Refreshed> {
    if asked.is_empty() {
        return None;
    }

    let changed: Vec<&Asked> = asked.iter().filter(|part| part.changed).collect();
    let named: BTreeSet<String> = changed.iter().map(|part| name_of(part)).collect();

    Some(Refreshed {
        asked: asked.len(),
        changed: changed.len(),
        named: named.into_iter().take(NAMED).collect(),
        smaller: smaller(asked, &changed),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MESSAGE: u64 = 500_000_000_000_000_001;
    const OTHER: u64 = 500_000_000_000_000_002;

    fn part(identifier: &str, message: u64, changed: bool) -> Asked {
        Asked {
            identifier: identifier.into(),
            message,
            user: 0,
            changed,
        }
    }

    #[test]
    fn the_smaller_target_covers_what_changed() {
        assert_eq!(sum_up(&[]), None);

        let composer = sum_up(&[
            part("composer.expressions", 0, true),
            part("composer-floating", 0, true),
            part("message-row", MESSAGE, false),
        ])
        .expect("a refresh");
        assert_eq!((composer.asked, composer.changed), (3, 2));
        assert_eq!(
            composer.named,
            ["composer-floating", "composer.expressions"]
        );
        assert_eq!(composer.smaller, None);

        let grid = sum_up(&[
            part("expression.sticker:1", 0, true),
            part("expression.sticker:2", 0, true),
            part("composer-floating", 0, false),
        ])
        .and_then(|refreshed| refreshed.smaller)
        .expect("a target");
        assert_eq!(
            (grid.kind, grid.value.as_str(), grid.asked),
            (TargetKind::Element, "expression.sticker:", 2)
        );

        let message = sum_up(&[
            part("message-row", MESSAGE, true),
            part("message-row", OTHER, false),
        ])
        .and_then(|refreshed| refreshed.smaller)
        .expect("a target");
        assert_eq!((message.kind, message.asked), (TargetKind::Message, 1));
    }

    #[test]
    fn nothing_is_offered_when_everything_changed() {
        let refreshed = sum_up(&[part("message-row", MESSAGE, true)]).expect("a refresh");

        assert_eq!(refreshed.smaller, None);
    }
}
