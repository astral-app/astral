use std::cell::RefCell;
use std::collections::BTreeSet;

use astral_core::settings::layout::{Source, kind_number, pages, render};
use astral_core::settings::model::{Row, Section};
use astral_core::settings::pages::{LAYOUT_ROWS, LAYOUT_SECTIONS, LAYOUT_VALUES};
use astral_core::support::translations::tr;
use serde_json::{Value, json};

#[derive(Default)]
struct Recording {
    values: RefCell<BTreeSet<String>>,
    rows: RefCell<BTreeSet<String>>,
    sections: RefCell<BTreeSet<String>>,
    developer: bool,
}

impl Source for Recording {
    fn value(&self, name: &str) -> Value {
        self.values.borrow_mut().insert(name.to_owned());

        json!(format!("<{name}>"))
    }

    fn rows(&self, name: &str) -> Vec<Row> {
        self.rows.borrow_mut().insert(name.to_owned());

        vec![Row::new(name, "", "", 0)]
    }

    fn section(&self, name: &str) -> Option<Section> {
        self.sections.borrow_mut().insert(name.to_owned());

        Some(Section::new(name, vec![Row::new(name, "", "", 0)]))
    }

    fn setting(&self, key: &str) -> bool {
        key == "developer-mode" && self.developer
    }
}

#[test]
fn every_declared_page_uses_only_names_pages_rs_provides() {
    let source = Recording {
        developer: true,
        ..Recording::default()
    };

    for route in pages().keys() {
        let page = serde_json::to_value(render(route, &source).expect(route))
            .unwrap()
            .to_string();
        assert!(
            !page.contains("ASTRAL_"),
            "{route} shows an untranslated key: {page}"
        );
    }

    let known = |list: &[&str]| {
        list.iter()
            .map(|name| (*name).to_owned())
            .collect::<BTreeSet<_>>()
    };

    assert_eq!(*source.values.borrow(), known(&LAYOUT_VALUES));
    assert_eq!(*source.rows.borrow(), known(&LAYOUT_ROWS));
    assert_eq!(*source.sections.borrow(), known(&LAYOUT_SECTIONS));

    for page in pages().values() {
        for row in page.sections.iter().flat_map(|section| &section.rows) {
            assert!(
                !row.insert.is_empty() || kind_number(&row.kind).is_some(),
                "{}: unknown kind {}",
                row.key,
                row.kind
            );
        }
    }
}

fn section_titles(page: &Value) -> Vec<&str> {
    page["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|section| section["title"].as_str().unwrap())
        .collect()
}

fn row_keys(section: &Value) -> Vec<&str> {
    section["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["key"].as_str().unwrap())
        .collect()
}

#[test]
fn general_page_groups_rows_under_appearance_backup_and_developer() {
    let page =
        serde_json::to_value(render("general", &Recording::default()).expect("general page"))
            .unwrap();
    assert_eq!(
        section_titles(&page),
        [
            "",
            "",
            tr("ASTRAL_APPEARANCE"),
            tr("ASTRAL_BACKUP"),
            tr("ASTRAL_DEVELOPER"),
            "built-in"
        ]
    );
    let sections = page["sections"].as_array().unwrap();
    assert_eq!(row_keys(&sections[0]), ["local-addons"]);
    assert_eq!(
        row_keys(&sections[1]),
        [
            "safe-mode",
            "reload",
            "link-opening",
            "permissions",
            "crashes",
            "notification-log",
            "forward-notifications",
            "messages",
            "recent-changes",
            "startup-timings",
            "scrolling",
            "space"
        ]
    );
    let safe_mode = &sections[1]["rows"][0];
    assert_eq!(safe_mode["kind"], 1);
    assert_eq!(safe_mode["on"], false);
    assert_eq!(safe_mode["icon"], "res://ic_mana_shield");
    assert!(sections[0]["rows"][1].get("subtitle").is_none());
    assert_eq!(
        row_keys(&sections[2]),
        [
            "built-in:astral.app-icons",
            "built-in:astral.cutout",
            "built-in:astral.arrange"
        ]
    );
    assert_eq!(
        row_keys(&sections[3]),
        ["sync", "export-backup", "import-backup"]
    );
    assert_eq!(
        row_keys(&sections[4]),
        [
            "developer-mode",
            "dev-bridges",
            "lua-console",
            "staff-devtools",
            "fps-overlay",
            "built-in:astral.network-inspector"
        ]
    );
    assert_eq!(sections[4]["rows"][0]["subtitle"], "<developer-subtitle>");
    assert_eq!(
        sections[4]["rows"][4]["subtitle"],
        tr("ASTRAL_FPS_OVERLAY_SUBTITLE")
    );
    assert_eq!(page["hero"]["title"], "");
    assert_eq!(page["hero"]["caption"], "<version>");
    assert!(page["hero"].get("icon").is_none());
    let tiles: Vec<&str> = page["tiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tile| tile["key"].as_str().unwrap())
        .collect();
    assert_eq!(tiles, ["soft-restart", "updates", "whats-new"]);
    assert_eq!(page["tiles"][1]["icon"], "res://ic_mana_download");
}

#[test]
fn updates_page_leads_with_a_status_hero_and_check_tile() {
    let page =
        serde_json::to_value(render("updates", &Recording::default()).expect("updates page"))
            .unwrap();
    assert_eq!(page["hero"]["title"], "<updates-title>");
    assert_eq!(page["hero"]["caption"], "<updates-caption>");
    assert_eq!(page["hero"]["icon"], "<updates-icon>");
    assert_eq!(page["tiles"][0]["key"], "refresh");
    assert_eq!(
        section_titles(&page),
        [
            tr("ASTRAL_INSTALLED"),
            tr("ASTRAL_ADDONS"),
            tr("ASTRAL_SETTINGS")
        ]
    );
    let sections = page["sections"].as_array().unwrap();
    assert_eq!(row_keys(&sections[0]), ["astral", "discord-build"]);
    assert_eq!(sections[0]["rows"][0]["detail"], "<astral-version>");
    assert_eq!(
        row_keys(&sections[2]),
        ["auto-update", "update-notifications", "daily-updates"]
    );
    assert!(sections[2]["rows"][0].get("subtitle").is_none());
}
