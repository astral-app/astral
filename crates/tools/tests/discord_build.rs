use std::collections::{BTreeMap, BTreeSet};

use astral_tools::discord_build::{
    Archived, Release, Screens, Shown, Surface, archived_from, compare, merged_index, outdated,
    report,
};

fn texts(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
    entries
        .iter()
        .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
        .collect()
}

fn names(entries: &[&str]) -> BTreeSet<String> {
    entries.iter().map(|name| (*name).to_owned()).collect()
}

fn old_surface() -> Surface {
    Surface {
        controls: names(&["composer", "dm.row:", "friends.root"]),
        texts: texts(&[("a", "Friends"), ("b", "Mute"), ("c", "Old")]),
        colors: texts(&[("TEXT (dark)", "#ffffffff")]),
    }
}

fn new_surface() -> Surface {
    Surface {
        controls: names(&["composer", "friends.root", "friends.sort"]),
        texts: texts(&[("a", "People"), ("b", "Mute"), ("d", "New")]),
        colors: texts(&[("TEXT (dark)", "#eeeeeeff")]),
    }
}

fn screens() -> Screens {
    let shown = |controls: &[&str], texts: &[&str]| Shown {
        controls: names(controls),
        texts: names(texts),
    };

    [
        ("friends".to_owned(), shown(&["friends.root"], &["Friends"])),
        ("home".to_owned(), shown(&["dm.row:12"], &["Mute"])),
        ("chat".to_owned(), shown(&["composer"], &["Mute"])),
    ]
    .into()
}

fn release(version: &str) -> Release {
    Release {
        version: version.into(),
        build: "1".into(),
    }
}

#[test]
fn only_screens_that_show_a_change_are_recorded_again() {
    let outdated = outdated(&screens(), &compare(&old_surface(), &new_surface()));

    assert_eq!(
        outdated,
        [
            (
                "friends".to_owned(),
                vec!["“Friends” is now “People”".to_owned()]
            ),
            ("home".to_owned(), vec!["`dm.row:` is gone".to_owned()]),
        ]
        .into()
    );
}

#[test]
fn the_report_names_every_kind_of_change() {
    let differences = compare(&old_surface(), &new_surface());
    let text = report(
        &release("358.0"),
        &release("359.0"),
        &differences,
        &screens(),
    );

    for line in [
        "## Discord 359.0 (1) next to 358.0 (1)",
        "### Screens to record again (2)",
        "- `friends.sort`",
        "- `dm.row:`",
        "- `TEXT (dark)`: #ffffffff → #eeeeeeff",
        "- “Friends” → “People”",
        "1 texts are new and 1 are gone.",
    ] {
        assert!(text.contains(line), "{line} is missing from\n{text}");
    }
}

#[test]
fn an_unchanged_build_says_so() {
    let differences = compare(&old_surface(), &old_surface());
    let text = report(
        &release("358.0"),
        &release("358.1"),
        &differences,
        &screens(),
    );

    assert!(text.contains("No control, text or colour the studio knows about changed."));
}

#[test]
fn names_archived_builds_by_platform_and_version() {
    let ios = archived_from("Discord 358.0 for iOS").expect("an iOS build");
    assert_eq!(ios.id, "ios-358.0");
    assert_eq!(ios.platform, "ios");
    assert_eq!(ios.palette, "ios-358.0.toml");

    let android = archived_from("Discord 359.211 libapp.so (Android)").expect("an Android build");
    assert_eq!(android.id, "android-359.211");
    assert_eq!(android.version, "359.211");

    assert_eq!(archived_from("Phoenix semantic colours"), None);
}

#[test]
fn archiving_a_build_again_replaces_its_entry_and_keeps_newest_first() {
    let older = archived_from("Discord 99.0 for iOS").expect("a build");
    let newer = archived_from("Discord 358.0 for iOS").expect("a build");
    let android = archived_from("Discord 359.211 libapp.so (Android)").expect("a build");
    let index: Vec<Archived> = merged_index(
        merged_index(merged_index(Vec::new(), older.clone()), android.clone()),
        newer.clone(),
    );
    let again = merged_index(index.clone(), newer.clone());

    assert_eq!(again, index);
    assert_eq!(
        index
            .iter()
            .map(|entry| entry.id.as_str())
            .collect::<Vec<_>>(),
        ["android-359.211", "ios-358.0", "ios-99.0"]
    );
}
