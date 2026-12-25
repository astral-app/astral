use std::io::Cursor;
use std::path::Path;

use astral_tools::dap::{Plugin, checked_breakpoints, stopped};
use astral_tools::framing::{frame, read_message};
use serde_json::json;

use crate::support;

fn plugin(folder: &Path) -> Plugin {
    std::fs::create_dir_all(folder.join("lib")).expect("folder");
    std::fs::write(
        folder.join("manifest.toml"),
        "id = \"you.probe\"\nmain = \"main.lua\"\n",
    )
    .expect("manifest");
    std::fs::write(folder.join("main.lua"), "").expect("main");
    std::fs::write(folder.join("lib/util.lua"), "").expect("module");

    Plugin::open(folder).expect("plugin")
}

#[test]
fn maps_files_to_chunks_and_back() {
    let folder = support::temporary("dap");
    let plugin = plugin(&folder.0);
    assert_eq!(
        plugin.chunk_for(&folder.0.join("main.lua")).as_deref(),
        Some("you.probe")
    );
    assert_eq!(
        plugin.chunk_for(&folder.0.join("lib/util.lua")).as_deref(),
        Some("you.probe/lib.util")
    );
    assert_eq!(plugin.chunk_for(Path::new("/elsewhere/main.lua")), None);
    assert_eq!(
        plugin.file_for("you.probe"),
        Some(folder.0.join("main.lua"))
    );
    assert_eq!(
        plugin.file_for("you.probe/lib.util"),
        Some(folder.0.join("lib/util.lua"))
    );
    assert_eq!(plugin.file_for("someone.else"), None);
}

#[test]
fn frames_and_reads_messages() {
    let message = json!({ "seq": 1, "type": "request", "command": "threads" });
    let mut stream = frame(&message);
    stream.extend(frame(&json!({ "seq": 2 })));
    let mut input = Cursor::new(stream);
    assert_eq!(read_message(&mut input), Some(message));
    assert_eq!(read_message(&mut input), Some(json!({ "seq": 2 })));
    assert_eq!(read_message(&mut input), None);
}

#[test]
fn only_a_line_with_code_can_have_a_breakpoint() {
    let source = "-- a comment\n\nlocal x = 1\nlocal fn f()\n\treturn x\nend\nprint(f())\n";
    let lines = astral_core::lua::compiler::lines_with_code(source);
    let wanted: Vec<_> = (1..=7).map(|line| json!({ "line": line })).collect();
    let shown = checked_breakpoints(&wanted, &lines, &[json!({ "line": 7, "error": "no" })]);
    let verified: Vec<_> = shown
        .iter()
        .filter(|shown| shown["verified"] == json!(true))
        .map(|shown| shown["line"].clone())
        .collect();

    assert_eq!(verified, [json!(3), json!(5), json!(6)]);
    assert_eq!(shown[6]["message"], "no");
}

#[test]
fn a_failed_condition_is_shown_with_the_pause() {
    let event = stopped(&json!({ "reason": "breakpoint", "problem": "attempt to index nil" }));

    assert_eq!(event["text"], "attempt to index nil");
    assert!(stopped(&json!({ "reason": "step" }))["text"].is_null());
}

#[test]
fn an_error_says_what_was_raised() {
    let event = stopped(&json!({ "reason": "exception", "problem": "main:3: oh no" }));

    assert_eq!(event["reason"], "exception");
    assert_eq!(event["description"], "Paused on an error");
    assert_eq!(event["text"], "main:3: oh no");
}
