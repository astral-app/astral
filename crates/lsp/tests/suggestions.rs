use astral_lsp::Server;
use astral_lsp::settings_keys::Keys;
use serde_json::{Value, json};

const URI: &str = "file:///studio/editor-1/main.lua";

fn compile(_: &str) -> Option<String> {
    None
}

fn send(server: &mut Server, message: &Value) -> Value {
    let mut output = Vec::new();
    server.handle(message, &mut output);
    let text = String::from_utf8(output).unwrap();

    serde_json::from_str(text.rsplit("\r\n\r\n").next().unwrap()).unwrap()
}

fn opened(server: &mut Server, text: &str) -> Value {
    send(
        server,
        &json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": { "uri": URI, "text": text } } }),
    )["params"]["diagnostics"]
        .clone()
}

#[test]
fn a_misspelled_api_marks_the_name_and_offers_the_fix() {
    let mut server = Server::new(compile, "test");
    let found = opened(&mut server, "local é = 1 astral.ui.tosat(\"hi\")\n");
    let range =
        json!({ "start": { "line": 0, "character": 12 }, "end": { "line": 0, "character": 27 } });

    assert_eq!(found[0]["range"], range);
    assert_eq!(
        found[0]["message"],
        "astral.ui.tosat is not part of the astral API; did you mean 'astral.ui.toast'?"
    );

    let actions = send(
        &mut server,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "textDocument/codeAction", "params": { "textDocument": { "uri": URI }, "range": range } }),
    );
    let action = &actions["result"][0];
    assert_eq!(action["title"], "Change to astral.ui.toast");
    assert_eq!(
        action["edit"]["changes"][URI],
        json!([{ "range": range, "newText": "astral.ui.toast" }])
    );
}

#[test]
fn a_method_call_in_a_ternary_offers_brackets() {
    let source = "local on, name = ...\nlocal shown = on ? name:upper() : name\n";

    let compile = |source: &str| {
        Some(
            astral_pluto::compile(source.as_bytes(), "@main.lua")
                .err()?
                .to_string(),
        )
    };

    let mut server = Server::new(compile, "test");
    let found = opened(&mut server, source);
    let range =
        json!({ "start": { "line": 1, "character": 19 }, "end": { "line": 1, "character": 31 } });

    assert_eq!(found[0]["range"], range);
    assert_eq!(found[0]["message"], astral_pluto::METHOD_CALL_IN_TERNARY);

    let actions = send(
        &mut server,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "textDocument/codeAction", "params": { "textDocument": { "uri": URI }, "range": range } }),
    );
    let action = &actions["result"][0];
    assert_eq!(action["title"], "Change to (name:upper())");
    assert_eq!(
        action["edit"]["changes"][URI],
        json!([{ "range": range, "newText": "(name:upper())" }])
    );
}

#[test]
fn an_unknown_name_with_nothing_close_offers_nothing() {
    let mut server = Server::new(compile, "test");
    let found = opened(&mut server, "astral.ui.hovercraft()\n");
    assert_eq!(
        found[0]["message"],
        "astral.ui.hovercraft is not part of the astral API"
    );
}

fn messages(schema: &str, source: &str) -> Vec<String> {
    Keys::collect(schema, [source])
        .problems(source)
        .into_iter()
        .map(|problem| problem.message)
        .collect()
}

#[test]
fn a_mistyped_setting_key_names_the_declared_one() {
    let expected = ["no setting is called 'enable'; did you mean 'enabled'?"];

    assert_eq!(
        messages(
            "[[setting]]\nkey = \"enabled\"\ntype = \"switch\"\n",
            "print(astral.settings.get(\"enable\"))\n"
        ),
        expected
    );
    assert_eq!(
        messages(
            "",
            "--@setting { key = \"enabled\", type = \"switch\" }\nprint(astral.settings.get(\"enable\"))\n"
        ),
        expected
    );
    assert_eq!(
        messages(
            "",
            "local section = astral.settings.section(\"A\")\nsection:switch(\"enabled\", \"Enabled\", true)\nprint(astral.settings.get(\"enable\"))\n"
        ),
        expected
    );
}

#[test]
fn stored_values_and_dynamic_keys_are_left_alone() {
    let schema = "[[setting]]\nkey = \"colors\"\ntype = \"switch\"\n";

    assert!(messages(schema, "print(astral.settings.get(\"last_seen\"))\n").is_empty());
    assert!(
        messages(
            schema,
            "astral.settings.set(\"color\", 1)\nprint(astral.settings.get(\"color\"))\n"
        )
        .is_empty()
    );
    assert!(
        messages(
            schema,
            "for _, name in { \"a\" } do astral.settings.switch(name, name, true) end\nprint(astral.settings.get(\"color\"))\n"
        )
        .is_empty()
    );
}
