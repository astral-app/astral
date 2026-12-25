use std::path::{Path, PathBuf};

use astral_lsp::Server;
use astral_lsp::workspace::uri_of;
use serde_json::{Value, json};

const MAIN: &str = r#"local hosts = require("lib.hosts")
local t = astral.i18n.t
local count = 1
local message = astral.discord.message("1", "2")

local fn bump(amount, label)
	count = count + amount
	return hosts.pick(label)
end

bump(2, "x")
print(t("TITLE"), t("FILES", { count = count }), astral.settings.get("enabled"))
"#;

const HOSTS: &str = r#"local M = {}

function M.pick(name)
	return M.other(name)
end

M.other = |name| -> name

return M
"#;

struct Plugin {
    root: PathBuf,
}

impl Plugin {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("astral-lsp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("lib")).unwrap();
        std::fs::create_dir_all(root.join("i18n")).unwrap();
        std::fs::write(
            root.join("manifest.toml"),
            "id = \"test.plugin\"\nmain = \"main.lua\"\n",
        )
        .unwrap();
        std::fs::write(root.join("main.lua"), MAIN).unwrap();
        std::fs::write(root.join("lib/hosts.lua"), HOSTS).unwrap();
        std::fs::write(
            root.join("settings.toml"),
            "[[setting]]\nkey = \"enabled\"\ntype = \"switch\"\n",
        )
        .unwrap();
        std::fs::write(
            root.join("i18n/en-US.toml"),
            "TITLE = \"Title\"\n\n[FILES]\none = \"{count} file\"\nother = \"{count} files\"\n",
        )
        .unwrap();
        std::fs::write(root.join("i18n/de.toml"), "TITLE = \"Titel\"\n").unwrap();
        Self { root }
    }

    fn uri(&self, file: &str) -> String {
        uri_of(&self.root.join(file))
    }
}

impl Drop for Plugin {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn compile(_: &str) -> Option<String> {
    None
}

fn request(server: &mut Server, method: &str, params: Value) -> Value {
    let mut output = Vec::new();
    server.handle(
        &json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }),
        &mut output,
    );
    let text = String::from_utf8(output).unwrap();
    let body = text.rsplit("\r\n\r\n").next().unwrap();
    serde_json::from_str(body).unwrap()
}

fn open(server: &mut Server, uri: &str, text: &str) {
    let mut output = Vec::new();
    server.handle(
        &json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": { "uri": uri, "text": text } } }),
        &mut output,
    );
}

fn at(text: &str, needle: &str, nth: usize) -> Value {
    let offset = text.match_indices(needle).nth(nth).unwrap().0;
    let line = text[..offset].matches('\n').count();
    let start = text[..offset].rfind('\n').map_or(0, |index| index + 1);
    json!({ "line": line, "character": offset - start })
}

fn position(uri: &str, text: &str, needle: &str, nth: usize) -> Value {
    json!({ "textDocument": { "uri": uri }, "position": at(text, needle, nth) })
}

fn server_for(plugin: &Plugin) -> Server {
    let mut server = Server::new(compile, "test");
    open(&mut server, &plugin.uri("main.lua"), MAIN);
    server
}

fn file_name(location: &Value) -> String {
    let uri = location["uri"].as_str().unwrap();
    Path::new(uri)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn definition_jumps_to_locals_module_fields_files_and_keys() {
    let plugin = Plugin::new("definition");
    let mut server = server_for(&plugin);
    let main = plugin.uri("main.lua");

    let local = request(
        &mut server,
        "textDocument/definition",
        position(&main, MAIN, "count", 1),
    );
    assert_eq!(
        local["result"][0]["range"]["start"],
        json!({ "line": 2, "character": 6 })
    );

    let field = request(
        &mut server,
        "textDocument/definition",
        position(&main, MAIN, "pick", 0),
    );
    assert_eq!(file_name(&field["result"][0]), "hosts.lua");
    assert_eq!(
        field["result"][0]["range"]["start"],
        json!({ "line": 2, "character": 11 })
    );

    let module = request(
        &mut server,
        "textDocument/definition",
        position(&main, MAIN, "lib.hosts", 0),
    );
    assert_eq!(file_name(&module["result"][0]), "hosts.lua");

    let setting = request(
        &mut server,
        "textDocument/definition",
        position(&main, MAIN, "enabled", 0),
    );
    assert_eq!(file_name(&setting["result"][0]), "settings.toml");
    assert_eq!(
        setting["result"][0]["range"]["start"],
        json!({ "line": 1, "character": 7 })
    );

    let text = request(
        &mut server,
        "textDocument/definition",
        position(&main, MAIN, "TITLE", 0),
    );
    assert_eq!(file_name(&text["result"][0]), "en-US.toml");

    let plural = request(
        &mut server,
        "textDocument/definition",
        position(&main, MAIN, "FILES", 0),
    );
    assert_eq!(file_name(&plural["result"][0]), "en-US.toml");
    assert_eq!(
        plural["result"][0]["range"]["start"],
        json!({ "line": 2, "character": 1 })
    );

    let sdk = request(
        &mut server,
        "textDocument/definition",
        position(&main, MAIN, "message(", 0),
    );
    let sdk_location = &sdk["result"][0];
    assert_eq!(file_name(sdk_location), "astral.lua");
    let sdk_text = std::fs::read_to_string(
        astral_lsp::workspace::path_of(sdk_location["uri"].as_str().unwrap()).unwrap(),
    )
    .unwrap();
    let line = sdk_location["range"]["start"]["line"].as_u64().unwrap() as usize;
    assert!(
        sdk_text
            .split('\n')
            .nth(line)
            .unwrap()
            .contains("astral.discord.message(")
    );
}

#[test]
fn references_span_every_module_of_the_plugin() {
    let plugin = Plugin::new("references");
    let mut server = server_for(&plugin);
    let main = plugin.uri("main.lua");

    let field = request(
        &mut server,
        "textDocument/references",
        json!({ "textDocument": { "uri": main }, "position": at(MAIN, "pick", 0), "context": { "includeDeclaration": true } }),
    );
    let files: Vec<String> = field["result"]
        .as_array()
        .unwrap()
        .iter()
        .map(file_name)
        .collect();
    assert_eq!(files, ["hosts.lua", "main.lua"]);

    let text = request(
        &mut server,
        "textDocument/references",
        json!({ "textDocument": { "uri": main }, "position": at(MAIN, "TITLE", 0), "context": { "includeDeclaration": true } }),
    );
    let mut files: Vec<String> = text["result"]
        .as_array()
        .unwrap()
        .iter()
        .map(file_name)
        .collect();
    files.sort();
    assert_eq!(files, ["de.toml", "en-US.toml", "main.lua"]);
}

#[test]
fn rename_rewrites_locals_and_module_fields_across_files() {
    let plugin = Plugin::new("rename");
    let mut server = server_for(&plugin);
    let main = plugin.uri("main.lua");

    let prepared = request(
        &mut server,
        "textDocument/prepareRename",
        position(&main, MAIN, "bump", 1),
    );
    assert_eq!(
        prepared["result"]["start"],
        json!({ "line": 10, "character": 0 })
    );

    let local = request(
        &mut server,
        "textDocument/rename",
        json!({ "textDocument": { "uri": main }, "position": at(MAIN, "amount", 0), "newName": "step" }),
    );
    assert_eq!(
        local["result"]["changes"][&main].as_array().unwrap().len(),
        2
    );

    let field = request(
        &mut server,
        "textDocument/rename",
        json!({ "textDocument": { "uri": main }, "position": at(MAIN, "pick", 0), "newName": "choose" }),
    );
    let changes = field["result"]["changes"].as_object().unwrap();
    assert_eq!(changes.len(), 2);
    assert_eq!(
        changes[&plugin.uri("lib/hosts.lua")]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let invalid = request(
        &mut server,
        "textDocument/rename",
        json!({ "textDocument": { "uri": main }, "position": at(MAIN, "amount", 0), "newName": "1bad" }),
    );
    assert!(
        invalid["error"]["message"]
            .as_str()
            .unwrap()
            .contains("not a valid name")
    );

    let sdk = request(
        &mut server,
        "textDocument/prepareRename",
        position(&main, MAIN, "message(", 0),
    );
    assert!(sdk["result"].is_null());
}

#[test]
fn inlay_hints_name_parameters_and_infer_call_types() {
    let plugin = Plugin::new("hints");
    let mut server = server_for(&plugin);
    let main = plugin.uri("main.lua");

    let hints = request(
        &mut server,
        "textDocument/inlayHint",
        json!({ "textDocument": { "uri": main } }),
    );
    let labels: Vec<&str> = hints["result"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hint| hint["label"].as_str().unwrap())
        .collect();

    assert!(labels.contains(&": module lib.hosts"));
    assert!(labels.contains(&": astral.Message?"));
    assert!(labels.contains(&"amount:"));
    assert!(labels.contains(&"label:"));
    assert!(labels.contains(&"key:"));
    assert!(!labels.iter().any(|label| label.starts_with(": integer")));
}

fn labels(server: &mut Server, uri: &str, text: &str, needle: &str) -> Vec<String> {
    open(server, uri, text);
    let offset = text.find(needle).unwrap() + needle.len();
    let line = text[..offset].matches('\n').count();
    let character = offset - text[..offset].rfind('\n').map_or(0, |at| at + 1);

    request(
        server,
        "textDocument/completion",
        json!({ "textDocument": { "uri": uri }, "position": { "line": line, "character": character } }),
    )["result"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["label"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn completion_knows_the_other_files_of_the_plugin() {
    let plugin = Plugin::new("completion");
    let mut server = server_for(&plugin);
    let main = plugin.uri("main.lua");
    let mut complete = |text: &str, needle: &str| labels(&mut server, &main, text, needle);

    assert_eq!(
        complete("local hosts = require(\"lib.hosts\")\nhosts.", "\nhosts."),
        ["other", "pick"]
    );
    assert_eq!(
        complete("print(astral.i18n.t(\"", "t(\""),
        ["TITLE", "FILES"]
    );
    assert_eq!(
        complete("local t = astral.i18n.t\nprint(t(\"\"))", "t(\""),
        ["TITLE", "FILES"]
    );
    assert_eq!(
        complete("if astral.settings.get(\"en\") then", "get(\"en"),
        ["enabled"]
    );
    assert_eq!(
        complete("local x = require('')", "require('"),
        ["lib.hosts"]
    );
}

#[test]
fn a_manifest_gets_the_names_of_the_permissions() {
    let plugin = Plugin::new("permissions");
    let mut server = server_for(&plugin);
    let text = "permissions = [\"ui.toasts\", \"\"]";
    let reply = request(
        &mut server,
        "astral/manifestCompletion",
        json!({ "text": text, "position": { "line": 0, "character": text.len() - 2 } }),
    );
    let names: Vec<&str> = reply["result"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["label"].as_str().unwrap())
        .collect();

    assert!(names.contains(&"ui.navigate"), "{names:?}");
    assert!(!names.contains(&"ui.toasts"), "{names:?}");
}

#[test]
fn document_symbols_outline_functions_and_module_fields() {
    let plugin = Plugin::new("symbols");
    let mut server = server_for(&plugin);
    let hosts = plugin.uri("lib/hosts.lua");
    open(&mut server, &hosts, HOSTS);

    let symbols = request(
        &mut server,
        "textDocument/documentSymbol",
        json!({ "textDocument": { "uri": hosts } }),
    );
    let names: Vec<(&str, u64)> = symbols["result"]
        .as_array()
        .unwrap()
        .iter()
        .map(|symbol| {
            (
                symbol["name"].as_str().unwrap(),
                symbol["kind"].as_u64().unwrap(),
            )
        })
        .collect();

    assert_eq!(names, [("M", 13), ("M.pick", 6)]);
}

fn renamed(source: &str, word: &str, nth: usize, name: &str) -> String {
    let mut server = Server::new(compile, "test");
    let uri = "file:///renamed.lua";
    open(&mut server, uri, source);
    let reply = request(
        &mut server,
        "textDocument/rename",
        json!({ "textDocument": { "uri": uri }, "position": at(source, word, nth), "newName": name }),
    );
    let mut edits: Vec<(usize, usize, String)> = reply["result"]["changes"][uri]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"))
        .iter()
        .map(|edit| {
            let offset = |place: &str| {
                let place = &edit["range"][place];
                let line = place["line"].as_u64().unwrap() as usize;
                let before: usize = source
                    .split('\n')
                    .take(line)
                    .map(|text| text.len() + 1)
                    .sum();
                before + place["character"].as_u64().unwrap() as usize
            };

            (
                offset("start"),
                offset("end"),
                edit["newText"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    edits.sort();

    let mut text = source.to_owned();

    for (start, end, new) in edits.iter().rev() {
        text.replace_range(*start..*end, new);
    }

    text
}

#[test]
fn renaming_a_parameter_renames_the_arguments_given_by_name() {
    let source = "local fn greet(name, loud)\n\treturn name\nend\nlocal other = fn(name) return name end\ngreet(name = 1, loud = 2)\nother(name = 3)\n";
    let expected = "local fn greet(who, loud)\n\treturn who\nend\nlocal other = fn(name) return name end\ngreet(who = 1, loud = 2)\nother(name = 3)\n";

    assert_eq!(renamed(source, "name, loud", 0, "who"), expected);
    assert_eq!(renamed(source, "name = 1", 0, "who"), expected);
}

#[test]
fn renaming_a_name_written_once_writes_both_out() {
    assert_eq!(
        renamed("local { name } = t\nprint(name)\n", "name", 0, "who"),
        "local { who = name } = t\nprint(who)\n"
    );
    assert_eq!(
        renamed(
            "local { name = title } = t\nprint(name)\n",
            "name",
            0,
            "who"
        ),
        "local { who = title } = t\nprint(who)\n"
    );
    assert_eq!(
        renamed(
            "local title = 1\nreturn { title=, body = title }\n",
            "title",
            0,
            "text"
        ),
        "local text = 1\nreturn { title = text, body = text }\n"
    );
}

#[test]
fn renaming_a_field_of_a_record_changes_every_place_that_names_it() {
    let source = "record Author { id: string, name: string }
record Reply { name: string, author: Author }
local name = \"x\"
local reply = Reply { name=, author = Author { id = \"1\", name = \"ada\" } }
reply.name = \"y\"
print(reply.name, reply.author.name, name)
local { author, name = name } = reply
local fn show(value)
	if value is Reply then print(value.name) end
end
";
    let renamed = renamed(source, "name: string", 1, "title");

    assert_eq!(
        renamed,
        "record Author { id: string, name: string }
record Reply { title: string, author: Author }
local name = \"x\"
local reply = Reply { title = name, author = Author { id = \"1\", name = \"ada\" } }
reply.title = \"y\"
print(reply.title, reply.author.name, name)
local { author, name = title } = reply
local fn show(value)
	if value is Reply then print(value.title) end
end
"
    );
}
