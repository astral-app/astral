use std::collections::BTreeMap;
use std::path::PathBuf;

use astral_lsp::Server;
use serde_json::{Value, json};

const HELPER: &str = "local helper = {}\nfn helper.greet()\n\treturn \"hi\"\nend\nreturn helper\n";
const RENAMED: &str = "local helper = {}\nfn helper.wave()\n\treturn \"hi\"\nend\nreturn helper\n";
const MAIN: &str = "local helper = require(\"lib.helper\")\nastral.log(helper.greet())\n";

struct Addon(PathBuf);

impl Addon {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("astral-lsp-{name}-{}", std::process::id()));
        std::fs::create_dir_all(root.join("lib")).expect("the folder");
        std::fs::write(root.join("manifest.toml"), "id = \"test.addon\"\n").expect("the manifest");
        std::fs::write(root.join("main.lua"), MAIN).expect("the main file");
        std::fs::write(root.join("lib/helper.lua"), HELPER).expect("the library");
        Self(root)
    }

    fn uri(&self, file: &str) -> String {
        format!("file://{}", self.0.join(file).display())
    }
}

impl Drop for Addon {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tell(
    server: &mut Server,
    method: &str,
    document: Value,
    text: Option<&str>,
) -> BTreeMap<String, usize> {
    let mut output = Vec::new();
    let changes = text.map_or_else(|| json!([]), |text| json!([{ "text": text }]));
    server.handle(
        &json!({ "jsonrpc": "2.0", "method": method, "params": { "textDocument": document, "contentChanges": changes } }),
        &mut output,
    );
    String::from_utf8(output)
        .expect("text")
        .split("Content-Length: ")
        .filter_map(|part| part.split_once("\r\n\r\n"))
        .map(|(_, body)| serde_json::from_str::<Value>(body).expect("a message"))
        .map(|message| {
            let shown = &message["params"];
            (
                shown["uri"].as_str().expect("a file").to_owned(),
                shown["diagnostics"].as_array().expect("problems").len(),
            )
        })
        .collect()
}

#[test]
fn renaming_a_library_function_marks_the_closed_file_that_uses_it() {
    let addon = Addon::new("closed-file");
    let (main, helper) = (addon.uri("main.lua"), addon.uri("lib/helper.lua"));
    let mut server = Server::new(|_| None, "test");
    let document = json!({ "uri": helper, "text": HELPER });

    let opened = tell(&mut server, "textDocument/didOpen", document.clone(), None);
    assert_eq!(opened, BTreeMap::from([(helper.clone(), 0)]));

    let renamed = tell(
        &mut server,
        "textDocument/didChange",
        document.clone(),
        Some(RENAMED),
    );
    assert_eq!(renamed.get(&main), Some(&1), "{renamed:?}");

    let restored = tell(
        &mut server,
        "textDocument/didChange",
        document.clone(),
        Some(HELPER),
    );
    assert_eq!(restored.get(&main), Some(&0), "{restored:?}");

    tell(
        &mut server,
        "textDocument/didChange",
        document.clone(),
        Some(RENAMED),
    );
    let closed = tell(&mut server, "textDocument/didClose", document, None);
    assert_eq!(closed.get(&main), Some(&0), "{closed:?}");
}
