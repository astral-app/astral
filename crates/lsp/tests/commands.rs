use astral_lsp::{DEVICE_COMMANDS, Server};
use serde_json::{Value, json};

fn compile(_: &str) -> Option<String> {
    None
}

fn echo(name: &str, arguments: &[Value]) -> Result<Value, String> {
    match name {
        "astral-dev.eval" => Ok(json!({ "ran": arguments })),
        _ => Err(format!("{name} failed")),
    }
}

fn request(server: &mut Server, method: &str, params: Value) -> Value {
    let mut output = Vec::new();
    server.handle(
        &json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }),
        &mut output,
    );
    let text = String::from_utf8(output).unwrap();
    let body = &text[text.find("\r\n\r\n").unwrap() + 4..];
    serde_json::from_str(body).unwrap()
}

#[test]
fn a_server_with_commands_advertises_and_runs_them() {
    let mut server = Server::new(compile, "test").with_commands(echo);
    let initialized = request(&mut server, "initialize", json!({}));

    assert_eq!(
        initialized["result"]["capabilities"]["executeCommandProvider"]["commands"],
        json!(DEVICE_COMMANDS)
    );

    let ran = request(
        &mut server,
        "workspace/executeCommand",
        json!({ "command": "astral-dev.eval", "arguments": ["main.lua", "return 1"] }),
    );
    assert_eq!(ran["result"], json!({ "ran": ["main.lua", "return 1"] }));

    let failed = request(
        &mut server,
        "workspace/executeCommand",
        json!({ "command": "astral-dev.push", "arguments": ["main.lua"] }),
    );
    assert_eq!(failed["error"]["message"], "astral-dev.push failed");
}

#[test]
fn a_server_without_commands_advertises_none() {
    let mut server = Server::new(compile, "test");
    let initialized = request(&mut server, "initialize", json!({}));

    assert!(initialized["result"]["capabilities"]["executeCommandProvider"].is_null());
    assert!(
        request(
            &mut server,
            "workspace/executeCommand",
            json!({ "command": "astral-dev.push" })
        )["error"]
            .is_object()
    );
}

fn hovered(text: &str, name: &str) -> Value {
    let mut server = Server::new(compile, "test");
    let uri = "file:///addon/main.lua";
    server.handle(
        &json!({ "method": "textDocument/didOpen", "params": { "textDocument": { "uri": uri, "text": text } } }),
        &mut Vec::new(),
    );

    request(
        &mut server,
        "textDocument/hover",
        json!({
            "textDocument": { "uri": uri },
            "position": { "line": 0, "character": text.find(name).unwrap() + 1 },
        }),
    )["result"]["contents"]["value"]
        .clone()
}

#[test]
fn built_in_functions_explain_themselves_on_hover() {
    let strip =
        "```pluto\nstring.strip(text: string, characters?: string): string\n```\n\nRemoves spaces";

    for text in [
        "print(string.strip(' a '))",
        "local name = ' a ' print(name:strip())",
        "local tidy = string.strip print(tidy)",
    ] {
        let name = if text.contains("tidy") {
            "tidy)"
        } else {
            "strip"
        };

        let shown = hovered(text, name);
        assert!(
            shown.as_str().is_some_and(|shown| shown.starts_with(strip)),
            "{text}: {shown}"
        );
    }

    assert_eq!(
        hovered("print({ strip = 1 })", "strip"),
        json!("```pluto\nstrip: integer\n```")
    );
    assert_eq!(
        hovered("local type = 1 print(type)", "type)"),
        json!("```pluto\ntype: integer\n```")
    );
}
