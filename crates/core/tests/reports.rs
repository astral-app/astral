use astral_core::diagnostics::reports::{
    add, first_frame, issue_url, list, mark_sent, plugin_failure, process_exit, text,
    unexpected_exit,
};

use astral_core::settings::pages::crash_fixes::{Versions, known};
use serde_json::json;

#[test]
fn reports_dedupe_cap_and_render() {
    let root = std::env::temp_dir().join(format!("astral-reports-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let directory = root.to_string_lossy().into_owned();

    unsafe {
        astral_core::diagnostics::reports::astral_reports_configure(
            directory.as_ptr().cast(),
            directory.len(),
        )
    };

    std::fs::write(
        root.join("reports.toml"),
        "[[reports]]\nkind = \"weird\"\n\n[[reports]]\nerror = \"token: secret123\"\ntitle = \"Old\"\n",
    )
    .unwrap();
    let loaded = list();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0]["detail"], "token: [redacted]");
    let environment = json!({
        "platform": "ios",
        "device": "iPhone",
        "plugins": ["astral.a"],
        "plugin_versions": ["astral.a@0.1.0"],
        "commit": "2e2f2c756",
        "package_version": "0.0.1~alpha.130",
        "binary_uuid": "807a912d-798a-3702-8889-a57158664190",
        "phoenix_uuid": "bc893919-ca31-3575-b708-ee4d03486c1f",
    });
    assert!(plugin_failure(
        "astral.a",
        "A",
        "boom",
        "calls, innermost first:\n  astral.a:2 in send (message string, token string)",
        &environment.clone()
    ));
    assert!(!plugin_failure(
        "astral.a",
        "A",
        "boom",
        "calls, innermost first:\n  astral.a:9 in the main chunk",
        &environment.clone()
    ));
    assert!(unexpected_exit(
        "astral.b",
        "events.on",
        environment.clone(),
        json!(["astral.b"])
    ));
    assert!(process_exit(
        "hang",
        100,
        2,
        "stuck",
        environment.clone(),
        ("astral.c", "node patch"),
        None
    ));
    assert!(!process_exit(
        "hang",
        100,
        2,
        "stuck",
        environment.clone(),
        ("astral.c", ""),
        None
    ));
    assert!(!process_exit(
        "other",
        100,
        2,
        "",
        environment.clone(),
        ("", ""),
        None
    ));
    assert!(!process_exit(
        "crash",
        150,
        4,
        "  ",
        environment.clone(),
        ("", ""),
        None
    ));
    let reports = list();
    assert_eq!(
        reports[0]["title"],
        "Discord stopped responding while astral.c was running"
    );
    assert_eq!(reports[0]["hook"], "node patch");
    assert_eq!(reports[1]["environment"]["plugins"], json!(["astral.b"]));
    assert_eq!(reports[1]["hook"], "events.on");
    assert_eq!(reports[2]["title"], "A stopped after errors");
    assert_eq!(
        reports[2]["detail"],
        "boom\n\ncalls, innermost first:\n  astral.a:2 in send (message string, token string)"
    );
    assert_eq!(reports[2]["environment"]["commit"], "2e2f2c756");
    assert_eq!(
        reports[2]["environment"]["package_version"],
        "0.0.1~alpha.130"
    );
    assert_eq!(
        reports[2]["environment"]["binary_uuid"],
        "807a912d-798a-3702-8889-a57158664190"
    );

    for index in 0..30 {
        add(&json!({"kind": "crash", "title": format!("crash {index}"), "detail": "x"}));
    }

    assert_eq!(list().len(), 20);
    let rendered = text(&reports[2]);
    assert!(rendered.starts_with("A stopped after errors\n\n| | |"));
    assert!(rendered.contains("| Device | iPhone |"));
    assert!(rendered.contains("| Commit | 2e2f2c756 |"));
    assert!(rendered.contains("| Package version | 0.0.1~alpha.130 |"));
    assert!(rendered.contains("| astral binary UUID | 807a912d-798a-3702-8889-a57158664190 |"));
    assert!(rendered.contains("| Phoenix UUID | bc893919-ca31-3575-b708-ee4d03486c1f |"));
    assert!(rendered.contains("| Plugin versions | astral.a@0.1.0 |"));
    let url = issue_url(&reports[2]);
    assert!(url.starts_with(
        "https://github.com/astral-app/astral/issues/new?title=A%20stopped%20after%20errors&body="
    ));
    assert!(url.ends_with("&labels=plugin"));
    let fingerprint = list()[0]["fingerprint"].as_str().unwrap().to_owned();
    assert!(mark_sent(
        &fingerprint,
        Some(&json!({"number": 12, "url": "https://evil.example/12"})),
        None
    ));
    let sent = list()
        .into_iter()
        .find(|report| report["fingerprint"] == fingerprint.as_str())
        .unwrap();
    assert_eq!(sent["sent"], true);
    assert!(sent.get("issue").is_none());
    assert!(mark_sent(
        &fingerprint,
        Some(&json!({"number": 12, "url": "https://github.com/astral-app/astral/issues/12"})),
        Some(&json!({"addon": "astral.a", "version": "0.2.0"}))
    ));
    let linked = list()
        .into_iter()
        .find(|report| report["fingerprint"] == fingerprint.as_str())
        .unwrap();
    assert_eq!(linked["issue"]["number"], 12);
    assert_eq!(linked["fixed"]["version"], "0.2.0");
    assert!(mark_sent(&fingerprint, None, None));
    assert!(list()[0].get("fixed").is_none());

    let fails_on = |version: &str| {
        let environment =
            json!({"astral": "0.1.0", "plugin_versions": [format!("astral.d@{version}")]});
        plugin_failure("astral.d", "D", "boom", "", &environment)
    };

    assert!(fails_on("0.1.9"));
    let failing = list()[0]["fingerprint"].as_str().unwrap().to_owned();
    let fix = json!({"addon": "astral.d", "version": "0.1.10"});
    assert!(mark_sent(&failing, None, Some(&fix)));
    assert!(!fails_on("0.1.9"));
    assert!(fails_on("0.1.10"));
    assert!(list()[0].get("sent").is_none());
    assert_eq!(
        list()
            .iter()
            .filter(|report| report["plugin"] == "astral.d")
            .count(),
        1
    );
    let trace = "java.lang.IllegalStateException: boom\n\tat a.b.c(C.kt:1)";
    assert!(process_exit(
        "crash",
        300,
        4,
        trace,
        environment.clone(),
        ("", ""),
        None
    ));
    assert!(process_exit(
        "crash",
        400,
        4,
        trace,
        environment.clone(),
        ("", ""),
        None
    ));
    assert!(!process_exit(
        "crash",
        400,
        4,
        trace,
        environment.clone(),
        ("", ""),
        None
    ));
    assert!(!process_exit(
        "crash",
        430,
        6,
        "SIGSEGV at 0x0",
        environment.clone(),
        ("", ""),
        None
    ));
    let crashes = list();
    assert_eq!(crashes[0]["fingerprint"], crashes[1]["fingerprint"]);
    let mut alpha = environment.clone();
    alpha["discord"] = json!("359.4 - Alpha · 359204");
    let discord_only = "SIGBUS at 0x76b4fe5686\n#00 libsqlite.so+0x11ce34";
    assert!(!process_exit(
        "crash",
        900,
        7,
        discord_only,
        alpha.clone(),
        ("", ""),
        None
    ));
    assert!(process_exit(
        "crash",
        1000,
        7,
        discord_only,
        alpha.clone(),
        ("astral.c", ""),
        None
    ));
    assert!(process_exit(
        "crash",
        1100,
        11,
        "SIGSEGV\n#00 libastral.so+0x10",
        alpha,
        ("", ""),
        None
    ));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_crash_summary_names_the_first_astral_frame() {
    let trace = "SIGSEGV at 0x0\n#00 libsqlite.so+0x11ce34\n#01 libastral.so+0x10 (astral_lua_call)\n#02 libc.so";

    assert_eq!(
        first_frame(trace),
        "#01 libastral.so+0x10 (astral_lua_call)"
    );
    assert_eq!(first_frame("SIGBUS\n#00 libsqlite.so+0x1"), "SIGBUS");
}

#[test]
fn a_recorded_fix_offers_the_update_until_it_is_installed() {
    let report = json!({
        "fixed": {"addon": "astral.a", "version": "0.0.8"},
        "environment": {"plugin_versions": ["astral.a@0.0.7"]},
    });

    let shown = |report: &serde_json::Value, installed: &str, newest: &str| {
        known(report, "A", |_| Versions {
            installed: installed.into(),
            newest: newest.into(),
        })
    };

    let offered = shown(&report, "0.0.7", "0.0.10").expect("fix");
    assert_eq!(offered.status, "Fixed in A 0.0.8");
    assert!(offered.update.is_some());
    assert_eq!(shown(&report, "0.0.7", "0.0.7").expect("fix").update, None);
    let done = shown(&report, "0.0.10", "0.0.10").expect("fix");
    assert_eq!(done.status, "Fixed in A 0.0.8, which you have");
    assert_eq!(done.update, None);

    let mut came_back = report;
    came_back["environment"]["plugin_versions"] = json!(["astral.a@0.0.8"]);
    assert_eq!(shown(&came_back, "0.0.8", "0.0.8"), None);
    assert_eq!(shown(&json!({"environment": {}}), "0.0.8", "0.0.8"), None);
}
