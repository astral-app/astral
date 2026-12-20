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
