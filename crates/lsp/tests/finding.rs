use astral_lsp::Server;
use astral_lsp::folding::{Fold, folds};
use astral_lsp::workspace::uri_of;
use serde_json::{Value, json};

const MAIN: &str = "local hosts = require(\"lib.hosts\")

local fn load(name)
	return hosts.pick(name)
end

local fn start()
	load(\"a\")
	load(\"b\")
end

start()
";

const HOSTS: &str = "local M = {}

fn M.pick(name)
	return M.other(name)
end

M.other = |name| -> name

return M
";

fn request(server: &mut Server, method: &str, params: Value) -> Value {
    let mut output = Vec::new();
    server.handle(
        &json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }),
        &mut output,
    );
    let text = String::from_utf8(output).unwrap();
    let body: Value = serde_json::from_str(text.rsplit("\r\n\r\n").next().unwrap()).unwrap();
    body["result"].clone()
}

fn open(server: &mut Server, uri: &str, text: &str) {
    server.handle(
        &json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": { "uri": uri, "text": text } } }),
        &mut Vec::new(),
    );
}

fn at(uri: &str, text: &str, needle: &str) -> Value {
    let offset = text.find(needle).unwrap();
    let line = text[..offset].matches('\n').count();
    let start = text[..offset].rfind('\n').map_or(0, |index| index + 1);
    json!({ "textDocument": { "uri": uri }, "position": { "line": line, "character": offset - start } })
}

fn with_addon(name: &str, check: impl FnOnce(&mut Server, &str)) {
    let root = std::env::temp_dir().join(format!("astral-lsp-{name}-{}", std::process::id()));
    std::fs::create_dir_all(root.join("lib")).unwrap();
    std::fs::write(root.join("manifest.toml"), "id = \"test.plugin\"\n").unwrap();
    std::fs::write(root.join("main.lua"), MAIN).unwrap();
    std::fs::write(root.join("lib/hosts.lua"), HOSTS).unwrap();

    let mut server = Server::new(|_| None, "test");
    let uri = uri_of(&root.join("main.lua"));
    open(&mut server, &uri, MAIN);
    check(&mut server, &uri);
    std::fs::remove_dir_all(&root).unwrap();
}

fn calls(server: &mut Server, direction: &str, item: &Value) -> Vec<(String, usize)> {
    let side = if direction == "incoming" {
        "from"
    } else {
        "to"
    };

    request(
        server,
        &format!("callHierarchy/{direction}Calls"),
        json!({ "item": item }),
    )
    .as_array()
    .unwrap()
    .iter()
    .map(|call| {
        (
            call[side]["name"].as_str().unwrap().to_owned(),
            call["fromRanges"].as_array().unwrap().len(),
        )
    })
    .collect()
}

#[test]
fn call_hierarchy_follows_calls_through_modules() {
    with_addon("calls", |server, uri| {
        let load = request(
            server,
            "textDocument/prepareCallHierarchy",
            at(uri, MAIN, "load(\"a"),
        )[0]
        .clone();
        assert_eq!(load["name"], "load");
        assert_eq!(calls(server, "incoming", &load), [("start".to_owned(), 2)]);
        assert_eq!(calls(server, "outgoing", &load), [("M.pick".to_owned(), 1)]);

        let pick = request(
            server,
            "textDocument/prepareCallHierarchy",
            at(uri, MAIN, "pick"),
        )[0]
        .clone();
        assert!(pick["uri"].as_str().unwrap().ends_with("lib/hosts.lua"));
        assert_eq!(calls(server, "incoming", &pick), [("load".to_owned(), 1)]);
        assert_eq!(
            calls(server, "outgoing", &pick),
            [("M.other".to_owned(), 1)]
        );

        let start = request(
            server,
            "textDocument/prepareCallHierarchy",
            at(uri, MAIN, "start"),
        )[0]
        .clone();
        assert_eq!(
            calls(server, "incoming", &start),
            [("main.lua".to_owned(), 1)]
        );

        let nothing = request(
            server,
            "textDocument/prepareCallHierarchy",
            at(uri, MAIN, "name"),
        );
        assert_eq!(nothing, Value::Null);
    });
}

#[test]
fn workspace_symbols_search_every_file_of_the_addon() {
    with_addon("symbols", |server, _| {
        let names = |server: &mut Server, query: &str| -> Vec<String> {
            request(server, "workspace/symbol", json!({ "query": query }))
                .as_array()
                .unwrap()
                .iter()
                .map(|symbol| symbol["name"].as_str().unwrap().to_owned())
                .collect()
        };

        assert_eq!(names(server, "MPK"), ["M.pick"]);
        assert_eq!(names(server, "load"), ["load"]);
        assert!(names(server, "").contains(&"hosts".to_owned()));
        assert!(names(server, "zz").is_empty());
    });
}

#[test]
fn a_name_is_highlighted_where_it_is_used() {
    let text = "local cart = {}\ncart.items = 1\nprint(cart.items, cart.name)\n";
    let uri = "file:///nowhere/main.lua";
    let mut server = Server::new(|_| None, "test");
    open(&mut server, uri, text);

    let mut lines = |needle: &str| -> Vec<u64> {
        request(
            &mut server,
            "textDocument/documentHighlight",
            at(uri, text, needle),
        )
        .as_array()
        .unwrap()
        .iter()
        .map(|found| found["range"]["start"]["line"].as_u64().unwrap())
        .collect()
    };

    assert_eq!(lines("cart"), [0, 1, 2, 2]);
    assert_eq!(lines("items"), [1, 2]);
    assert!(lines("= {}").is_empty());
}

#[test]
fn blocks_tables_and_comments_fold() {
    let text = "-- one
-- two
local t = {
	1,
}
if t then
	f()
elseif u then
	g()
else
	h()
end
class A
	x = 1

	fn go(
		a
	)
		return a
	end
end
on(function()
	f()
end)
local s = f(1) do g() end
";

    let fold = |first, last| Fold {
        first,
        last,
        is_comment: false,
    };

    assert_eq!(
        folds(text),
        [
            Fold {
                first: 0,
                last: 1,
                is_comment: true
            },
            fold(2, 3),
            fold(5, 6),
            fold(7, 8),
            fold(9, 10),
            fold(12, 19),
            fold(17, 18),
            fold(21, 22),
        ]
    );
}
