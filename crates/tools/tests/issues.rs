use std::collections::BTreeMap;

use serde_json::json;

use astral_tools::issues::{
    Form, Issue, Plugin, authors_text, bugs_in, form_of, new_bugs, plan, read_plugins, sections,
    stale_after, with_plugin_options,
};

const BUG_BODY: &str = "### Platform\n\niOS\n\n### How astral is installed\n\nSideloaded IPA\n\n### Where is the problem?\n\nA plugin\n\n### Plugin\n\nNone\n\n### Environment\n\ndebug card\n\n### What happened?\n\nThe button does nothing.\n\n### Steps to reproduce\n\nOpen astral";

fn bug_form() -> Form {
    let path = astral_tools::repo::path(&[".github", "ISSUE_TEMPLATE", "bug-report.yml"]);
    form_of(
        "bug-report.yml",
        &std::fs::read_to_string(path).expect("bug form"),
    )
}

fn plugins() -> Vec<Plugin> {
    vec![
        Plugin {
            id: "astral.mark-all-as-read".into(),
            name: "Mark All As Read".into(),
            authors: vec!["1288283101402763326".into(), "224617799434108928".into()],
        },
        Plugin {
            id: "astral.translate".into(),
            name: "Translate".into(),
            authors: vec!["224617799434108928".into()],
        },
    ]
}

fn maintainers() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("224617799434108928".into(), "castdrian".into()),
        ("1288283101402763326".into(), "Vanitywya".into()),
    ])
}

fn issue<'a>(title: &'a str, body: &'a str, labels: &'a [String], closed: bool) -> Issue<'a> {
    Issue {
        title,
        body,
        labels,
        closed,
    }
}

#[test]
fn reads_the_required_fields_of_the_bug_form() {
    let form = bug_form();
    assert_eq!(
        form.required,
        [
            "Platform",
            "How astral is installed",
            "Where is the problem?",
            "Environment",
            "What happened?",
            "Steps to reproduce"
        ]
    );
    assert_eq!(sections(BUG_BODY)["Plugin"], "None");
}

#[test]
fn assigns_the_authors_of_a_plugin_named_in_the_title() {
    let decided = plan(
        &issue(
            "bug: Mark All as Read button not working",
            BUG_BODY,
            &[],
            false,
        ),
        &[bug_form()],
        &plugins(),
        &maintainers(),
    );

    assert!(!decided.close_as_invalid && !decided.ask_for_plugin);
    assert_eq!(decided.plugin.as_deref(), Some("Mark All As Read"));
    assert_eq!(decided.assignees, ["Vanitywya", "castdrian"]);
}

#[test]
fn asks_for_the_plugin_when_neither_the_form_nor_the_title_names_one() {
    let decided = plan(
        &issue("bug: a button is broken", BUG_BODY, &[], false),
        &[bug_form()],
        &plugins(),
        &maintainers(),
    );

    assert!(decided.ask_for_plugin && decided.assignees.is_empty());

    let picked = BUG_BODY.replace("### Plugin\n\nNone", "### Plugin\n\nTranslate");
    let decided = plan(
        &issue("bug: a button is broken", &picked, &[], false),
        &[bug_form()],
        &plugins(),
        &maintainers(),
    );
    assert!(!decided.ask_for_plugin);
    assert_eq!(decided.assignees, ["castdrian"]);
}

#[test]
fn closes_issues_that_follow_no_form_and_reopens_them_once_they_do() {
    let decided = plan(
        &issue("it broke", "pls fix", &[], false),
        &[bug_form()],
        &plugins(),
        &maintainers(),
    );
    assert!(decided.close_as_invalid);

    let missing_steps = BUG_BODY.replace("Open astral", "_No response_");
    assert!(
        plan(
            &issue("bug: x", &missing_steps, &[], false),
            &[bug_form()],
            &plugins(),
            &maintainers()
        )
        .close_as_invalid
    );

    let labels = ["invalid".to_owned()];
    let decided = plan(
        &issue("bug: x", BUG_BODY, &labels, true),
        &[bug_form()],
        &plugins(),
        &maintainers(),
    );
    assert!(decided.reopen && !decided.close_as_invalid);
}

#[test]
fn finds_the_plugin_id_in_a_crash_title() {
    let crash = Form {
        file: "crash-report.yml".into(),
        required: vec!["Platform".into()],
    };
    let decided = plan(
        &issue(
            "crash: Discord closed while astral.translate was running",
            "### Platform\n\niOS",
            &[],
            false,
        ),
        &[crash],
        &plugins(),
        &maintainers(),
    );

    assert_eq!(decided.assignees, ["castdrian"]);
}

#[test]
fn the_bug_form_lists_every_plugin() {
    let path = astral_tools::repo::path(&[".github", "ISSUE_TEMPLATE", "bug-report.yml"]);
    let current = std::fs::read_to_string(path).expect("bug form");
    let plugins = read_plugins().expect("plugins");

    assert!(plugins.len() > 90);
    assert_eq!(
        with_plugin_options(&current, &plugins).as_deref(),
        Some(current.as_str()),
        "run astral issues forms"
    );
}

#[test]
fn waits_a_week_before_closing() {
    let now = 1_766_000_000;
    assert!(!stale_after("2025-12-15T00:00:00Z", now));
    assert!(stale_after("2025-12-01T00:00:00Z", now));
}

#[test]
fn mentions_authors_who_cannot_be_assigned() {
    assert_eq!(
        authors_text("Mark All As Read", &["Vanitywya".into(), "xMimiez".into()]),
        "This is about Mark All As Read, which @Vanitywya and @xMimiez wrote."
    );
}

#[test]
fn a_failing_addon_is_reported_once() {
    let crash = |message: &str| {
        json!({
            "failure": { "message": message },
            "steps": ["a restart"],
            "test": "phone.restart()\n",
        })
    };
    let reports = [
        json!({ "id": "astral.calm", "crashes": [] }),
        json!({ "id": "astral.one", "crashes": [crash("one:3: broke\ntrace"), crash("one:3: broke\nother")] }),
        json!({ "id": "astral.two", "crashes": [crash("two:9: broke")] }),
    ]
    .map(|report| format!("REPORT {report}\n"))
    .concat();
    let found = bugs_in(&format!("running 1 test\n{reports}"));
    assert_eq!(found.len(), 3);
    assert!(found[0].text.contains("1. a restart"), "{}", found[0].text);

    let fresh = new_bugs(found.clone(), &[]);
    let titles: Vec<&str> = fresh.iter().map(|bug| bug.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "astral.one fails: one:3: broke",
            "astral.two fails: two:9: broke"
        ]
    );

    let known = [json!({ "body": format!("{}\ntext", fresh[0].marker) })];
    assert_eq!(new_bugs(found, &known).len(), 1);
}
