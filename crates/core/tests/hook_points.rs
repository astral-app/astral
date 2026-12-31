use astral_core::lua::host::ui::event_permission;
use astral_core::support::enums::{ALL, Event};

const PAGE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../docs/developer/plugins/hook-points.mdx"
);
const REFERENCE: &str = include_str!("../../../docs/plugins.md");
const HEADER: &str = "---
title: 'Hook Points'
description: 'Every place a plugin can attach code, and the permission each needs.'
icon: 'link'
---

A plugin changes Discord only through these hooks. Events arrive through `astral.events.on(astral.Event.<Name>, fn)`; every other hook is an API that takes a callback. This page is generated from astral's source by `whizzler test -p astral-core --test core hook_points`; rerun it with `ASTRAL_UPDATE_DOCS=1` after adding a hook.
";

fn event_rows() -> String {
    let (_, members) = ALL
        .iter()
        .find(|(name, _)| *name == "Event")
        .expect("the Event enum");

    members
        .iter()
        .map(|(member, value)| {
            let event = Event::parse(value).expect("a known event");
            let permission = event_permission(event).value();
            format!("| `astral.Event.{member}` | `{value}` | `{permission}` |\n")
        })
        .collect()
}

const ONE_SHOT: &[&str] = &[
    "after",
    "authorize",
    "cancel_web_auth",
    "confirm",
    "convert",
    "edit",
    "pick",
    "pixels",
    "read_upload",
    "request",
    "share_file",
    "sheet",
    "socket",
    "stream",
    "text",
    "web_auth",
];

fn arguments(signature: &str) -> &str {
    signature
        .find(['(', '{'])
        .map_or("", |start| &signature[start + 1..])
}

fn takes_a_callback(signature: &str) -> bool {
    arguments(signature)
        .split(|character: char| !character.is_alphanumeric() && character != '_')
        .any(|word| {
            matches!(
                word,
                "fn" | "handler" | "callback" | "execute" | "request" | "response"
            )
        })
}

fn is_hook(signature: &str) -> bool {
    let name = signature.split(['(', '{']).next().unwrap_or("");
    let verb = name.rsplit('.').next().unwrap_or("");

    takes_a_callback(signature) && !ONE_SHOT.contains(&verb) && !name.starts_with("events.on")
}

fn callback_rows() -> String {
    let mut rows: Vec<String> = REFERENCE
        .lines()
        .filter_map(|line| {
            let signature = line.strip_prefix("| `astral.")?.split('`').next()?;
            is_hook(signature).then(|| format!("| `astral.{signature}` |\n"))
        })
        .collect();
    rows.dedup();

    rows.concat()
}

fn page() -> String {
    format!(
        "{HEADER}\n## Events\n\n| Event | Name | Permission |\n| --- | --- | --- |\n{}\n## Other hooks\n\nEach registers a function astral calls whenever its moment comes, until the plugin stops. The [API reference](https://github.com/astral-app/astral/blob/main/docs/plugins.md) says when it runs and which permission it needs.\n\n| API |\n| --- |\n{}",
        event_rows(),
        callback_rows()
    )
}

#[test]
fn hook_points_page_matches_the_source() {
    let expected = page();

    if std::env::var_os("ASTRAL_UPDATE_DOCS").is_some() {
        std::fs::write(PAGE, &expected).expect("write hook-points.mdx");
    }

    assert_eq!(
        std::fs::read_to_string(PAGE).unwrap_or_default(),
        expected,
        "docs/developer/plugins/hook-points.mdx is stale; rerun with ASTRAL_UPDATE_DOCS=1"
    );
}
