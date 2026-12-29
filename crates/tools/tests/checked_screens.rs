use std::collections::BTreeMap;

use astral_tools::checked_screens::{CheckedScreen, checked, rebuilt, report};

fn settings(builds: &[(&str, u64)]) -> BTreeMap<String, CheckedScreen> {
    BTreeMap::from([(
        "settings".to_owned(),
        CheckedScreen {
            names: "settings.row.account".to_owned(),
            builds: builds
                .iter()
                .map(|(build, size)| ((*build).to_owned(), *size))
                .collect(),
        },
    )])
}

fn sized(size: u64) -> BTreeMap<String, u64> {
    BTreeMap::from([("settings".to_owned(), size)])
}

#[test]
fn a_screen_discord_rebuilt_is_not_supported() {
    let before = settings(&[("128703", 14_876)]);

    assert!(rebuilt(&before, &sized(15_632)).is_empty());

    let changed = rebuilt(&before, &sized(11_840));
    assert_eq!(changed.len(), 1);
    assert!(report(&changed).contains("14876 on build 128703"));

    let both = settings(&[("128703", 14_876), ("128739", 11_840)]);
    assert!(rebuilt(&both, &sized(11_840)).is_empty());
    assert!(rebuilt(&both, &sized(15_632)).is_empty());
}

#[test]
fn a_screen_that_lost_its_name_is_reported() {
    let changed = rebuilt(&settings(&[("128703", 14_876)]), &BTreeMap::new());

    assert!(changed[0].contains("settings.row.account"));
    assert!(report(&[]).is_empty());
}

#[test]
fn the_listed_screens_can_be_read() {
    assert!(checked().expect("a list").contains_key("settings"));
}
