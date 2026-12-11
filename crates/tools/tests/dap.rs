use std::io::Cursor;
use std::path::Path;

use astral_tools::dap::Plugin;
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
