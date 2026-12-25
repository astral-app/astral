use astral_core::app::notices::{Dismissal, Shown};

fn shown(id: &str, group: &str, summary: bool) -> Shown {
    Shown {
        id: id.to_owned(),
        group: group.to_owned(),
        summary,
    }
}

fn withdrawn(prefix: &str, id: &str, group: &str, shown: &[Shown]) -> Vec<usize> {
    Dismissal {
        prefix: prefix.to_owned(),
        id: id.to_owned(),
        group: group.to_owned(),
    }
    .withdrawn(shown)
}

#[test]
fn an_addon_takes_away_only_its_own_notifications() {
    let shown = [
        shown("a/1", "a/chat", false),
        shown("a/2", "a/chat", false),
        shown("a/3", "", false),
        shown("a.b/1", "a.b/chat", false),
        shown("", "", false),
    ];

    assert_eq!(withdrawn("a/", "", "", &shown), [0, 1, 2]);
    assert_eq!(withdrawn("a/", "a/2", "", &shown), [1]);
    assert_eq!(withdrawn("a/", "", "a/chat", &shown), [0, 1]);
    assert!(withdrawn("a/", "a.b/1", "", &shown).is_empty());
    assert!(withdrawn("", "", "", &shown).is_empty());
}

#[test]
fn a_group_summary_leaves_with_the_last_of_its_notifications() {
    let shown = [
        shown("", "a/chat", true),
        shown("a/1", "a/chat", false),
        shown("a/2", "a/chat", false),
        shown("", "a/other", true),
        shown("a/3", "a/other", false),
    ];

    assert_eq!(withdrawn("a/", "a/1", "", &shown), [1]);
    assert_eq!(withdrawn("a/", "", "a/chat", &shown), [0, 1, 2]);
    assert_eq!(withdrawn("a/", "a/3", "", &shown), [3, 4]);
}
