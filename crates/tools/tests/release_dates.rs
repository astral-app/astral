use std::collections::BTreeMap;

use astral_tools::release_dates::{Dates, from_log, write};

#[test]
fn the_first_and_last_version_commits_give_the_dates() {
    assert_eq!(
        from_log("300\n200\n100\n"),
        Some(Dates {
            added: 100,
            updated: 300
        })
    );
    assert_eq!(from_log(""), None);
}

#[test]
fn dates_go_to_the_addon_of_the_right_kind_and_stay_put_when_written_again() {
    let catalog = "[[plugins]]\nid = \"same\"\n\n[[plugins.authors]]\nname = \"someone\"\n\n[[themes]]\nid = \"same\"\n";
    let dates = BTreeMap::from([(
        ("plugins".to_owned(), "same".to_owned()),
        Dates {
            added: 100,
            updated: 300,
        },
    )]);
    let written = write(catalog, &dates).unwrap();

    assert_eq!(
        written,
        "[[plugins]]\nid = \"same\"\nadded = 100\nupdated = 300\n\n[[plugins.authors]]\nname = \"someone\"\n\n[[themes]]\nid = \"same\"\n"
    );
    assert_eq!(write(&written, &dates).unwrap(), written);
}
