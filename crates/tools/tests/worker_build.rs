use astral_tools::worker::{exported_handlers, shim};

#[test]
fn finds_the_event_handlers_the_glue_exports() {
    let glue = "export function fetch(req, env, ctx) {}\nexport function __worker_init_state() {}\nexport function scheduled(event, env, ctx) {}\nexport class MinifyConfig {}\n";

    assert_eq!(exported_handlers(glue), vec!["fetch", "scheduled"]);
}

#[test]
fn shim_initialises_the_module_and_forwards_each_handler() {
    let text = shim(&["fetch"], &[]);

    assert!(text.starts_with(
        "import * as glue from \"./glue.js\";\nimport module from \"./glue_bg.wasm\";"
    ));
    assert!(text.contains("glue.initSync({ module });"));
    assert!(text.contains("fetch: (event, env, context) => glue.fetch(event, env, context),"));
    assert!(!text.contains("scheduled"));
}
