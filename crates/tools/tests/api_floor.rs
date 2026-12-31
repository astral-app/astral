use astral_core::plugins::package::ApiVersion;
use astral_tools::api_floor::{Snapshot, api_of, declared, floor, introduced, raised};
use astral_tools::lua_enums::fixed;

fn snapshot(api: ApiVersion, functions: &[&str]) -> Snapshot {
    let sdk = functions
        .iter()
        .map(|name| format!("---Docs; API 0.9.9.\nfunction {name}(value) end\n"))
        .collect();

    Snapshot { api, sdk }
}

fn history() -> std::collections::BTreeMap<String, ApiVersion> {
    let released = [
        snapshot(
            ApiVersion::new(0, 1, 30),
            &["astral.ui.sheet", "astral.net.request"],
        ),
        snapshot(ApiVersion::new(0, 1, 20), &["astral.net.request"]),
    ];
    let current = snapshot(
        ApiVersion::new(0, 2, 0),
        &[
            "astral.ui.sheet",
            "astral.net.request",
            "astral.bus.emit",
            "astral.i18n.number",
        ],
    );

    introduced(&released, &current)
}

#[test]
fn a_function_dates_from_the_oldest_release_that_declares_it() {
    let found = history();
    assert_eq!(
        found.get("astral.net.request"),
        Some(&ApiVersion::default())
    );
    assert_eq!(
        found.get("astral.ui.sheet"),
        Some(&ApiVersion::new(0, 1, 30))
    );
    assert_eq!(
        found.get("astral.bus.emit"),
        Some(&ApiVersion::new(0, 2, 0))
    );
    assert_eq!(
        found.get("astral.i18n.number"),
        Some(&ApiVersion::new(0, 2, 0)),
        "names with digits, such as i18n, are dated too"
    );
    assert_eq!(
        api_of("pub const API_VERSION: ApiVersion = ApiVersion::new(0, 1, 7);"),
        Some(ApiVersion::new(0, 1, 7))
    );
}

#[test]
fn a_deleted_release_does_not_make_its_functions_newer() {
    let released = [
        snapshot(ApiVersion::new(0, 17, 0), &["astral.ui.sheet"]),
        snapshot(
            ApiVersion::new(0, 19, 0),
            &["astral.ui.sheet", "astral.messages.hook"],
        ),
    ];
    let current = snapshot(
        ApiVersion::new(0, 19, 0),
        &["astral.ui.sheet", "astral.messages.hook"],
    );

    assert_eq!(
        introduced(&released, &current).get("astral.messages.hook"),
        Some(&ApiVersion::new(0, 18, 0))
    );
}

#[test]
fn the_floor_ignores_calls_in_strings_and_comments() {
    let source = "-- astral.bus.emit(\"x\")\nlocal note = \"astral.bus.emit(1)\"\nastral.ui.sheet({}, fn() end)\n".to_owned();
    assert_eq!(
        floor(&[source], &history()),
        Some((ApiVersion::new(0, 1, 30), "astral.ui.sheet".to_owned()))
    );
}

#[test]
fn raises_or_inserts_min_api_version() {
    let manifest = "id = \"astral.x\"\nversion = \"0.0.1\"\nmin_api_version = \"0.1.2\"\n";
    assert_eq!(declared(manifest), ApiVersion::new(0, 1, 2));
    assert!(raised(manifest, ApiVersion::new(0, 1, 54)).contains("min_api_version = \"0.1.54\"\n"));
    let bare = "id = \"astral.x\"\nversion = \"0.0.1\"\nicon = \"X\"\n";
    assert_eq!(
        raised(bare, ApiVersion::new(0, 1, 9)),
        "id = \"astral.x\"\nversion = \"0.0.1\"\nmin_api_version = \"0.1.9\"\nicon = \"X\"\n"
    );
}

#[test]
fn raises_the_matching_catalog_entry_only() {
    let catalog = "[[plugins]]\nid = \"astral.a\"\nversion = \"0.0.1\"\nmin_api_version = \"0.1.2\"\n\n[[plugins]]\nid = \"astral.b\"\nversion = \"0.0.1\"\nmin_api_version = \"0.1.2\"\n";
    let raised =
        astral_tools::api_floor::raised_in_catalog(catalog, "astral.b", ApiVersion::new(0, 1, 9));
    assert_eq!(
        raised,
        "[[plugins]]\nid = \"astral.a\"\nversion = \"0.0.1\"\nmin_api_version = \"0.1.2\"\n\n[[plugins]]\nid = \"astral.b\"\nversion = \"0.0.1\"\nmin_api_version = \"0.1.9\"\n"
    );
}

#[test]
fn rewrites_unambiguous_enum_literals() {
    let source = "astral.events.on(\"app.foreground\", fn() end)\n";
    assert_eq!(
        fixed(source),
        "astral.events.on(astral.Event.AppForeground, fn() end)\n"
    );
}

#[test]
fn enum_tables_and_class_methods_raise_the_floor() {
    let released = [Snapshot {
        api: ApiVersion::new(0, 1, 54),
        sdk: "function Section:switch(key) end\nastral.Event = Event\n".to_owned(),
    }];

    let current = Snapshot {
        api: ApiVersion::new(0, 2, 0),
        sdk: "function Section:switch(key) end\nfunction Section:entities(key) end\nastral.Event = Event\nastral.DispatchType = DispatchType\n".to_owned(),
    };

    let found = introduced(&released, &current);

    assert_eq!(
        floor(
            &["local x = astral.DispatchType.MessageCreate\n".to_owned()],
            &found
        ),
        Some((ApiVersion::new(0, 2, 0), "astral.DispatchType".to_owned()))
    );
    assert_eq!(
        floor(
            &["section:entities(\"users\")\nsection:switch(\"on\")\n".to_owned()],
            &found
        ),
        Some((ApiVersion::new(0, 2, 0), ":entities".to_owned()))
    );
    assert_eq!(
        floor(
            &["section:switch(\"on\")\nastral.Event.Message\n".to_owned()],
            &found
        )
        .map(|(version, _)| version),
        Some(ApiVersion::default())
    );
}

#[test]
fn a_constant_raises_the_floor_without_a_call() {
    let current = Snapshot {
        api: ApiVersion::new(0, 35, 0),
        sdk: "astral.json = {}\n---@type userdata\nastral.json.null = nil\n".to_owned(),
    };

    let found = introduced(&[snapshot(ApiVersion::new(0, 34, 0), &[])], &current);

    assert_eq!(
        floor(&["value.name = astral.json.null\n".to_owned()], &found),
        Some((ApiVersion::new(0, 35, 0), "astral.json.null".to_owned()))
    );
}

#[test]
fn a_hook_that_waits_raises_the_floor() {
    let floor_of = |hook: &str| {
        floor(
            &[format!("astral.messages.hook({{ send = {hook} }})\n")],
            &std::collections::BTreeMap::new(),
        )
        .map(|(version, _)| version)
    };

    assert_eq!(
        floor_of("fn(message) astral.sleep(5) return message end"),
        Some(ApiVersion::new(0, 37, 0))
    );
    assert_eq!(floor_of("fn() return astral.net.HOLD end"), None);
}
