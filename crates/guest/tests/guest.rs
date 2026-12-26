use astral_guest::{EventNames, Guest, Motion, Names, Payload, Tree, child_edits};
use astral_wire::capture::{CapturedScreen, decode};
use astral_wire::cursor::Cursor;
use astral_wire::events::{event_text, event_value};
use astral_wire::format::{Span, scan};
use astral_wire::tag::Op;
use serde_json::Value;

const SCREENS: [&str; 6] = ["flow", "session", "pages", "tour", "voice", "emoji"];

fn captured(name: &str) -> CapturedScreen {
    let path = format!(
        "{}/../../apps/web/public/screens/{name}.bin",
        env!("CARGO_MANIFEST_DIR")
    );
    decode(&std::fs::read(path).expect("a captured screen")).expect("a capture")
}

fn identifier(screen: &CapturedScreen) -> Option<u16> {
    screen
        .properties
        .iter()
        .position(|name| name.as_deref() == Some("accessibilityId"))
        .and_then(|index| u16::try_from(index).ok())
}

fn assert_same(shown: &Tree, shown_id: i32, wanted: &Tree, wanted_id: i32) {
    let shown_view = shown.view(shown_id).expect("a shown view");
    let wanted_view = wanted.view(wanted_id).expect("a wanted view");
    assert_eq!(shown_view.kind, wanted_view.kind);
    assert_eq!(shown_view.props, wanted_view.props);
    let wanted_children: Vec<i32> = wanted_view
        .children
        .iter()
        .filter(|child| wanted.view(**child).is_some())
        .copied()
        .collect();
    assert_eq!(shown_view.children.len(), wanted_children.len());

    for (shown_child, wanted_child) in shown_view.children.iter().zip(wanted_children) {
        assert_same(shown, *shown_child, wanted, wanted_child);
    }
}

#[test]
fn batches_rebuild_every_captured_screen() {
    let first = captured(SCREENS[0]);
    let mut guest = Guest::new(identifier(&first));
    let mut host = Tree::default();

    for name in SCREENS {
        let screen = captured(name);
        let mut wanted = Tree::default();

        for batch in &screen.batches {
            assert!(wanted.apply(batch), "{name} has an unreadable batch");

            let Some(root) = wanted.root() else {
                continue;
            };

            if let Some(update) = guest.show(&wanted) {
                assert!(host.apply(&update), "the guest wrote an unreadable batch");
            }

            assert_same(&host, host.root().expect("a root"), &wanted, root);
            assert_eq!(host.motion(), wanted.motion());
            assert_eq!(host.len(), guest.shown().len());
        }
    }
}

#[test]
fn showing_the_same_screen_twice_sends_nothing() {
    let screen = captured("flow");
    let mut wanted = Tree::default();

    for batch in &screen.batches {
        wanted.apply(batch);
    }

    let mut guest = Guest::new(identifier(&screen));
    assert!(guest.show(&wanted).is_some());
    assert!(guest.show(&wanted).is_none());
}

fn rendered(names: &[Option<String>], batch: &[u8]) -> Value {
    astral_wire::replay::render_batches(names.to_vec(), &[batch.to_vec()])["tree"].clone()
}

#[test]
fn a_newer_build_adds_its_names_to_the_table() {
    let mut names = Names::default();
    names.adopt(&captured("flow").properties);
    let newer = captured("emoji").properties;
    assert!(newer.len() > names.table().len());
    assert!(names.adopt(&newer).changes_nothing());
    assert_eq!(names.table(), newer);
}

#[test]
fn a_build_that_reorders_its_names_translates_to_one_table() {
    let screen = captured("flow");
    let mut reordered = screen.properties.clone();
    reordered.reverse();
    let mut names = Names::default();
    names.adopt(&reordered);
    let translation = names.adopt(&screen.properties);
    assert!(!translation.changes_nothing());
    let mut wanted = Tree::default();

    for batch in &screen.batches {
        wanted.apply(batch);
    }

    let own = Guest::new(identifier(&screen))
        .show(&wanted)
        .expect("a batch");
    let shared = Guest::new(names.id("accessibilityId"))
        .show(&translation.translate(&wanted))
        .expect("a batch");
    assert_eq!(
        rendered(&screen.properties, &own),
        rendered(names.table(), &shared)
    );
}

#[test]
fn events_carry_readable_payloads() {
    let names = captured("flow").properties;
    astral_wire::properties::resolve_names(&names);
    let events = EventNames(&names);
    let typed = events
        .encode("changeText", 7, &Payload::Text("hé".into()))
        .expect("a typed event");
    let slid = events
        .encode("change", 7, &Payload::Number(0.25))
        .expect("a slid event");
    assert_eq!(event_text(&typed[8..]).as_deref(), Some("hé"));
    assert_eq!(event_value(&slid[8..]), Some(0.25));
    assert!(events.encode("no such event", 7, &Payload::Empty).is_none());
}

const EVERY_SCREEN: [&str; 18] = [
    "android", "emoji", "extras", "extras2", "extras3", "extras4", "extras6", "flow", "menus",
    "more", "pages", "picks", "rooms", "session", "sheets", "social", "tour", "voice",
];

#[test]
fn child_lists_change_with_the_operation_discord_chose() {
    let (mut alike, mut other) = (0, 0);

    for name in EVERY_SCREEN {
        let mut tree = Tree::default();

        for batch in &captured(name).batches {
            let before = tree.clone();
            let mut spans = vec![Span::default(); batch.len()];
            let used = scan(batch, &mut spans).expect("a readable batch");
            tree.apply(batch);

            for span in &spans[..used] {
                let is_edit = span.op == Op::EditChildren as u8;

                if !is_edit && span.op != Op::SetChildren as u8 {
                    continue;
                }

                let (Some(old), Some(new)) = (before.view(span.id), tree.view(span.id)) else {
                    continue;
                };

                if child_edits(&old.children, &new.children).is_some() == is_edit {
                    alike += 1;
                } else {
                    other += 1;
                }
            }
        }
    }

    assert!(alike > 1800, "{alike}");
    assert!(other <= 2, "{other} of {alike}");
}

#[test]
fn edits_lead_from_any_list_to_any_other() {
    let mut seed = 7_u64;
    let mut below = |limit: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as usize % limit
    };

    for _ in 0..500 {
        let before: Vec<i32> = (0..40).filter(|_| below(4) > 0).collect();
        let mut after: Vec<i32> = before.iter().copied().filter(|_| below(5) > 0).collect();

        for added in 100..100 + below(4) as i32 {
            after.insert(below(after.len() + 1), added);
        }

        let Some(edits) = child_edits(&before, &after) else {
            continue;
        };
        let mut rest = before.iter().copied();
        let mut built = Vec::new();

        for edit in edits {
            built.extend(rest.by_ref().take(edit.keep));
            rest.by_ref().take(edit.drop).for_each(drop);
            built.extend(edit.added);
        }

        built.extend(rest);
        assert_eq!(built, after);
    }
}

#[test]
fn every_recorded_animation_is_understood() {
    let (mut followed, mut unknown) = (0, Vec::new());

    for name in EVERY_SCREEN {
        let mut motion = Motion::default();

        for batch in &captured(name).batches {
            let mut spans = vec![Span::default(); batch.len()];
            let used = scan(batch, &mut spans).expect("a readable batch");

            for span in spans[..used]
                .iter()
                .filter(|span| span.op == Op::SharedValues as u8)
            {
                let mut cursor = Cursor::new(batch, span.start + 1);
                let words: Vec<u32> = (0..cursor.read32()).map(|_| cursor.read32()).collect();

                match motion.follow(&words) {
                    Ok(()) => followed += 1,
                    Err(rest) => unknown.push((name, rest[..rest.len().min(24)].to_vec())),
                }
            }
        }
    }

    assert!(
        unknown.is_empty(),
        "{followed} followed, unlike {unknown:?}"
    );
    assert!(followed > 1000, "{followed}");
}

#[test]
fn a_list_is_told_where_to_start_once() {
    let screen = captured("session");
    let mut guest = Guest::new(identifier(&screen));
    let mut wanted = Tree::default();
    let mut told = 0;

    for batch in &screen.batches {
        wanted.apply(batch);

        for update in guest.show(&wanted).into_iter().chain(guest.show(&wanted)) {
            let mut spans = vec![Span::default(); update.len()];
            let used = scan(&update, &mut spans).expect("a readable batch");
            told += spans[..used]
                .iter()
                .filter(|span| span.op == Op::Command as u8)
                .count();
        }
    }

    assert!(told > 0);
}
