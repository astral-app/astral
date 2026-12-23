use astral_lsp::Server;
use serde_json::{Value, json};

const URI: &str = "file:///studio/editor-1/main.lua";
const TEXT: &str = "local fn save(text)
	astral.storage.set('note', text)
end
local fn press(handlers)
	save('x')
	astral.time.after(5, || -> astral.ui.refresh())
	handlers.done()
end
local fn total(a, b)
	return a + b
end
astral.ui.insert({ id = 'x' }, fn(node)
	if node.text then
		save(node.text)
	end
end)
";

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

fn open(server: &mut Server) -> Value {
    send(
        server,
        json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": { "uri": URI, "languageId": "lua", "version": 1, "text": TEXT } } }),
    )
}

fn hover(server: &mut Server, line: usize, character: usize) -> Value {
    let reply = send(
        server,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "textDocument/hover", "params": { "textDocument": { "uri": URI }, "position": { "line": line, "character": character } } }),
    );
    reply["result"]["contents"]["value"].clone()
}

#[test]
fn hover_says_what_a_function_can_do() {
    let mut server = Server::new(compile, "test");
    open(&mut server);

    assert_eq!(
        hover(&mut server, 3, 10),
        "**Uses**\n- storage: `astral.storage.set` on line 2, through save\n\n**Uses later**\n- redraw: `astral.ui.refresh` on line 6, through the function at line 6\n\n**Unknown**\n\nCan't follow `handlers.done`, which may do more."
    );
    assert_eq!(
        hover(&mut server, 8, 10),
        "Uses nothing that needs a permission, and draws nothing again."
    );
    assert_eq!(hover(&mut server, 9, 9), Value::Null);
}

#[test]
fn slow_calls_a_check_may_skip_are_information() {
    let mut server = Server::new(compile, "test");
    let published = open(&mut server);
    let problems = published["params"]["diagnostics"].as_array().unwrap();
    let slow: Vec<&Value> = problems
        .iter()
        .filter(|problem| {
            problem["message"]
                .as_str()
                .is_some_and(|message| message.contains("redraw"))
        })
        .collect();

    assert_eq!(slow.len(), 1, "{published}");
    assert_eq!(slow[0]["severity"], 3);
    assert_eq!(slow[0]["range"]["start"]["line"], 1);
}
