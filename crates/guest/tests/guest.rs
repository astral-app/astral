use astral_guest::{EventNames, Guest, Names, Payload, Tree};
use astral_wire::capture::{CapturedScreen, decode};
use astral_wire::events::{event_text, event_value};
use serde_json::Value;

const SCREENS: [&str; 6] = ["flow", "session", "settings", "tour", "voice", "emoji"];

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
