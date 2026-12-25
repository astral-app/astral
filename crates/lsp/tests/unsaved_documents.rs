use astral_lsp::Server;
use serde_json::{Value, json};

fn compile(_: &str) -> Option<String> {
    None
}

fn send(server: &mut Server, message: Value) -> Value {
    let mut output = Vec::new();
    server.handle(&message, &mut output);
    let text = String::from_utf8(output).unwrap();

    text.rsplit("\r\n\r\n")
        .next()
        .and_then(|body| serde_json::from_str(body).ok())
        .unwrap_or(Value::Null)
}

#[test]
fn definition_works_in_a_document_with_no_folder_on_disk() {
    let mut server = Server::new(compile, "test");
    let uri = "file:///studio/editor-1/main.lua";
    let text = "local fn greet()\nend\ngreet()\n";

    send(
        &mut server,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "capabilities": {} } }),
    );
    send(
        &mut server,
        json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": { "uri": uri, "languageId": "lua", "version": 1, "text": text } } }),
    );
    let reply = send(
        &mut server,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "textDocument/definition", "params": { "textDocument": { "uri": uri }, "position": { "line": 2, "character": 1 } } }),
    );

    let result = &reply["result"];

    let location = if result.is_array() {
        &result[0]
    } else {
        result
    };

    assert_eq!(location["uri"], uri, "{reply}");
    assert_eq!(location["range"]["start"]["line"], 0, "{reply}");
}

#[test]
fn an_editor_can_check_documents_itself() {
    let opened = |options: Value| {
        let mut server = Server::new(compile, "test");

        send(
            &mut server,
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "capabilities": {}, "initializationOptions": options } }),
        );

        send(
            &mut server,
            json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": { "uri": "file:///main.lua", "languageId": "lua", "version": 1, "text": "local a = 1\n" } } }),
        )
    };

    assert_eq!(
        opened(Value::Null)["method"],
        "textDocument/publishDiagnostics"
    );
    assert_eq!(opened(json!({ "publishDiagnostics": false })), Value::Null);
}
