use std::path::{Path, PathBuf};

use astral_lint::blueprint::layout::{Layout, layout_of};
use astral_lint::blueprint::spec::Api;
use astral_lint::blueprint::{refresh, to_graph, to_lua};
use astral_lint::format::format;
use astral_lint::syntax::{parse, print};
use serde_json::json;

fn plugin_sources() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../addons/plugins");
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).expect("plugin folder") {
            let path = entry.expect("entry").path();
            let tests = path.file_name().is_some_and(|name| name == "tests");
            if path.is_dir() && !tests {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "lua") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

fn api() -> Api {
    Api::from([(
        "astral.events.on".to_owned(),
        vec![
            "event".to_owned(),
            "callback".to_owned(),
            "types".to_owned(),
        ],
    )])
}

#[test]
fn every_plugin_comes_back_from_its_blueprint_unchanged() {
    let mut failures = Vec::new();
    for path in plugin_sources() {
        let source = std::fs::read_to_string(&path).expect("source");
        let graph = to_graph(&source, &api(), &Layout::default()).expect("graph");
        match to_lua(&graph, &source) {
            Ok(lua) if lua == format(&source) => {}
            Ok(_) => failures.push(format!("{}: differs", path.display())),
            Err(error) => failures.push(format!("{}: {error}", path.display())),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn every_plugin_blueprint_prints_canonically_once_its_spans_are_gone() {
    let mut failures = Vec::new();
    for path in plugin_sources() {
        let source = std::fs::read_to_string(&path).expect("source");
        let mut graph = to_graph(&source, &api(), &Layout::default()).expect("graph");
        for node in &mut graph.nodes {
            node.span = None;
        }
        let expected = print(&parse(&source).expect("parse"), None);
        match to_lua(&graph, &source) {
            Ok(lua) if lua == expected => {}
            Ok(_) => failures.push(format!("{}: differs", path.display())),
            Err(error) => failures.push(format!("{}: {error}", path.display())),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn editing_one_pin_rewrites_only_its_statement() {
    let source = "local a = {  1,2 }\nprint(\"hi\")\nlocal b = 3\n";
    let mut graph = to_graph(source, &api(), &Layout::default()).expect("graph");
    let call = graph
        .nodes
        .iter_mut()
        .find(|node| node.kind == "call")
        .expect("call");
    call.values.insert("a1".into(), json!("\"bye\""));
    assert_eq!(
        to_lua(&graph, source).expect("lua"),
        "local a = {  1,2 }\nprint(\"bye\")\nlocal b = 3\n"
    );
}

#[test]
fn an_api_call_reads_as_the_sdk_function() {
    let source = "astral.events.on(astral.Event.MessageCreate, fn(event)\n\tprint(event)\nend)\n";
    let graph = to_graph(source, &api(), &Layout::default()).expect("graph");
    let call = graph
        .nodes
        .iter()
        .find(|node| node.kind == "call")
        .expect("call");
    let spec = astral_lint::blueprint::spec::spec_of(&call.kind, &call.values, false, &api());
    assert_eq!(spec.title, "astral.events.on");
    let labels: Vec<&str> = spec.inputs.iter().map(|pin| pin.label.as_str()).collect();
    assert_eq!(labels, ["", "event", "callback"]);
    assert!(graph.nodes.iter().any(|node| node.kind == "closure"));
}

#[test]
fn a_refresh_keeps_node_ids_and_moved_positions() {
    let source = "local a = 1\nprint(a)\n";
    let mut graph = to_graph(source, &api(), &Layout::default()).expect("graph");
    let call = graph
        .nodes
        .iter_mut()
        .find(|node| node.kind == "call")
        .expect("call");
    call.x = 900.0;
    call.moved = true;
    let id = call.id;
    let refreshed = refresh(&graph, "local a = 2\nprint(a)\n", &api()).expect("refresh");
    let call = refreshed
        .nodes
        .iter()
        .find(|node| node.kind == "call")
        .expect("call");
    assert_eq!((call.id, call.x), (id, 900.0));
    assert_eq!(layout_of(&refreshed).positions.len(), 1);
}

#[test]
fn every_node_of_a_plugin_gets_its_own_place() {
    let source = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../addons/plugins/chat-bubbles/main.lua"),
    )
    .expect("source");
    let graph = to_graph(&source, &api(), &Layout::default()).expect("graph");
    let mut places: Vec<(i64, i64)> = graph
        .nodes
        .iter()
        .map(|node| (node.x as i64, node.y as i64))
        .collect();
    places.sort();
    places.dedup();
    assert_eq!(places.len(), graph.nodes.len());
}

#[test]
fn pluto_classes_come_back_from_their_blueprint() {
    let source = "local class Counter extends Base\n\tfn __construct(start)\n\t\tself.value = start ?? 0\n\tend\n\n\tfn bump()\n\t\tself.value += 1\n\t\treturn self\n\tend\nend\n\nprint(new Counter(41):bump().value)\n";
    let graph = to_graph(source, &api(), &Layout::default()).expect("graph");
    assert!(graph.nodes.iter().any(|node| node.kind == "class"));
    assert!(graph.nodes.iter().any(|node| node.kind == "new"));
    assert_eq!(to_lua(&graph, source).expect("lua"), format(source));
    let mut spanless = graph.clone();
    for node in &mut spanless.nodes {
        node.span = None;
    }
    assert_eq!(
        to_lua(&spanless, source).expect("lua"),
        print(&parse(source).expect("parse"), None)
    );
    assert_eq!(print(&parse(source).expect("parse"), None), format(source));
}
