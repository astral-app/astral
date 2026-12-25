use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use astral_lsp::Server;
use astral_lsp::navigation::{Context, Edit};
use astral_lsp::reshape::{Proposal, Selection, proposals};
use astral_lsp::workspace::{Files, uri_of};
use serde_json::{Value, json};

const ROOT: &str = "/addon";
const NAME: &str = "Give this value a name";
const FUNCTION: &str = "Move the selected lines into a function";
const INLINE: &str = "Put the value in place of this variable";
const MATCH: &str = "Turn this if into a match";

fn compile(source: &str) -> Option<String> {
    let source = source
        .replace("fn ", "function ")
        .replace("fn(", "function(");

    Some(
        astral_pluto::compile(source.as_bytes(), "@main.lua")
            .err()?
            .to_string(),
    )
}

/// Takes out the marks around the selection.
fn marked(source: &str) -> (String, Selection) {
    let start = source.find('«').unwrap();
    let text = source.replacen('«', "", 1);
    let end = text.find('»').unwrap_or(start);

    (text.replacen('»', "", 1), Selection { start, end })
}

fn applied(text: &str, edits: &[Edit]) -> String {
    let mut edits = edits.to_vec();
    edits.sort_by_key(|edit| edit.span.start);

    edits.iter().rev().fold(text.to_owned(), |mut text, edit| {
        text.replace_range(edit.span.start..edit.span.end, &edit.text);
        text
    })
}

fn offered(files: &BTreeMap<String, String>, path: &Path, selection: Selection) -> Vec<Proposal> {
    let entries = BTreeMap::new();

    let context = Context {
        path: path.to_owned(),
        text: &files[&uri_of(path)],
        root: Some(PathBuf::from(ROOT)),
        files: Files::new(files),
        entries: &entries,
        sdk: None,
        is_one_file: false,
    };

    let modules = |module: &str| context.module_source(module);

    proposals(&context, &modules, compile, selection, true)
}

fn reshaped(source: &str, title: &str) -> Option<Result<String, String>> {
    let (text, selection) = marked(source);
    let path = Path::new(ROOT).join("main.lua");
    let files = BTreeMap::from([(uri_of(&path), text.clone())]);
    let found = offered(&files, &path, selection)
        .into_iter()
        .find(|proposal| proposal.title == title)?;

    Some(found.outcome.map(|change| {
        let after = applied(&text, &change.edits[&path]);

        if let Some(offset) = change.name {
            let is_name = after[offset..].starts_with(|letter: char| letter.is_alphabetic());
            assert!(is_name, "no name at {offset} in {after}");
        }

        after
    }))
}

#[track_caller]
fn gives(title: &str, source: &str, wanted: &str) {
    let found = reshaped(source, title).unwrap_or_else(|| panic!("not offered for {source}"));
    assert_eq!(found.as_deref(), Ok(wanted), "{source}");
}

#[track_caller]
fn refuses(title: &str, source: &str, wanted: &str) {
    let found = reshaped(source, title).unwrap_or_else(|| panic!("not offered for {source}"));
    let reason = found.expect_err(source);
    assert!(reason.contains(wanted), "{source}: {reason}");
}

#[test]
fn a_value_gets_a_name() {
    gives(
        NAME,
        "if a then\n\tprint(1, «user.name .. '!'»)\nend\n",
        "if a then\n\tlocal value = user.name .. '!'\n\tprint(1, value)\nend\n",
    );
    gives(
        NAME,
        "local user = ...\nprint(«user.name», 1)\n",
        "local user = ...\nlocal name = user.name\nprint(name, 1)\n",
    );
    gives(NAME, "«load_it()»\n", "local load_it2 = load_it()\n");
    gives(
        NAME,
        "local text = $\"a {«string.upper('x')»} b\"\n",
        "local upper = string.upper('x')\nlocal text = $\"a {upper} b\"\n",
    );
    gives(
        NAME,
        "while go do wait(«500») end\n",
        "while go do local value = 500\nwait(value) end\n",
    );
}

#[test]
fn a_value_that_would_change_keeps_its_place() {
    for (source, reason) in [
        ("print(a and «b.c»)\n", "isn't always needed"),
        ("print(a?.b(«c.d»))\n", "isn't always needed"),
        ("while «next_one()» do end\n", "each time"),
        ("if a then elseif «b()» then end\n", "isn't always needed"),
        ("print(a(), «b()»)\n", "run later"),
        ("print(«unknown()»)\n", "more than one value"),
        ("local a, b = «f()»\n", "more than one value"),
        ("local s = ...\ns = 1\nprint(s, «f()», 1)\n", "could change"),
        ("local f = |x| -> «x + 1»\n", "own"),
        ("local x = try «f()»\n", "'try'"),
    ] {
        refuses(NAME, source, reason);
    }
}

#[test]
fn a_variable_gives_way_to_its_value() {
    gives(
        INLINE,
        "local «a = 1 + b\nprint(a * 2)\n",
        "print((1 + b) * 2)\n",
    );
    gives(INLINE, "local a = f()\nprint(«a)\n", "print((f()))\n");
    gives(INLINE, "local a = f()\nprint(«a, 1)\n", "print(f(), 1)\n");
    gives(
        INLINE,
        "local «a = 'x'\nlocal b = 2\nlocal function f() return a:upper() end\n",
        "local b = 2\nlocal function f() return ('x'):upper() end\n",
    );
    gives(
        INLINE,
        "local «title = f()\nshow({ title= })\n",
        "show({ title = f() })\n",
    );
}

#[test]
fn a_variable_that_matters_stays() {
    for (source, reason) in [
        ("local «a = f()\nprint(a, a)\n", "used 2 times"),
        ("local «a = 1\n", "nothing uses it"),
        ("local «a = 1\na = 2\n", "another value later"),
        ("local «a = f()\ng()\nprint(a)\n", "other code runs"),
        ("local «a = f()\nprint(g(), a)\n", "run later"),
        ("local «a = f()\nwhile a do end\n", "each time"),
        ("local «a, b = f()\nprint(a)\n", "together"),
        (
            "local x = 1\nlocal «a = x\nlocal x = 2\nprint(a)\n",
            "other code runs",
        ),
    ] {
        refuses(INLINE, source, reason);
    }
}

#[test]
fn lines_become_a_function() {
    gives(
        FUNCTION,
        "local count = 0\n\n-- shows it\nlocal function show(user, size)\n\tlocal big = size * 2\n\t«local text = user.name\n\tcount += 1\n\tprint(text, big)»\nend\n",
        "local count = 0\n\nlocal function extracted(user, big)\n\tlocal text = user.name\n\tcount += 1\n\tprint(text, big)\nend\n\n-- shows it\nlocal function show(user, size)\n\tlocal big = size * 2\n\textracted(user, big)\nend\n",
    );
    gives(
        FUNCTION,
        "function show(size)\n\t«size = size + 1\n\tlocal half = size / 2»\n\tprint(size, half)\nend\n",
        "local function extracted(size)\n\tsize = size + 1\n\tlocal half = size / 2\n\treturn size, half\nend\n\nfunction show(size)\n\tlocal half\n\tsize, half = extracted(size)\n\tprint(size, half)\nend\n",
    );
    gives(
        FUNCTION,
        "local fn show(a, ...)\n\t«if a then return 1 end\n\treturn ...»\nend\n",
        "local fn extracted(a, ...)\n\tif a then return 1 end\n\treturn ...\nend\n\nlocal fn show(a, ...)\n\treturn extracted(a, ...)\nend\n",
    );
    gives(
        FUNCTION,
        "local M = {}\nfunction M:show()\n\t«print(self.name)\n\tprint([[\n\tkept]])»\nend\n",
        "local M = {}\nlocal function extracted(self)\n\tprint(self.name)\n\tprint([[\n\tkept]])\nend\n\nfunction M:show()\n\textracted(self)\nend\n",
    );
    gives(
        FUNCTION,
        "local a = 1\n«local b = a + 1\nprint(b)»\nprint(b)\n",
        "local a = 1\nlocal function extracted()\n\tlocal b = a + 1\n\tprint(b)\n\treturn b\nend\n\nlocal b = extracted()\nprint(b)\n",
    );
}

#[test]
fn lines_that_belong_to_their_function_stay() {
    for (source, reason) in [
        (
            "for i = 1, 3 do\n\t«if i > 1 then break end»\nend\n",
            "'break'",
        ),
        (
            "for i = 1, 3 do\n\t«print(i)\n\tcontinue»\nend\n",
            "'continue'",
        ),
        (
            "local function f(a)\n\t«if a then return end\n\tprint(a)»\nend\n",
            "some cases",
        ),
        (
            "local function f(a)\n\t«a += 1»\n\treturn function() return a end\nend\n",
            "'a' changes",
        ),
        ("local function f()\n\t«defer g() end»\nend\n", "'defer'"),
        (
            "local function f(a)\n\t«if a then\n\t\tprint(»a) end\nend\n",
            "whole statements",
        ),
    ] {
        refuses(FUNCTION, source, reason);
    }

    gives(
        FUNCTION,
        "local function f(a)\n\t«for i = 1, a do if i > 2 then break end end»\nend\n",
        "local function extracted(a)\n\tfor i = 1, a do if i > 2 then break end end\nend\n\nlocal function f(a)\n\textracted(a)\nend\n",
    );
}

#[test]
fn a_chain_of_ifs_becomes_a_match() {
    gives(
        MATCH,
        "«if kind == 'a' or kind == 'b' then\n\t-- both\n\tone()\nelseif 3 == kind then two()\nelse\n\tthree()\nend\n",
        "match kind do\ncase 'a', 'b' then\n\t-- both\n\tone()\ncase 3 then\n\ttwo()\ncase _ then\n\tthree()\nend\n",
    );
    gives(
        MATCH,
        "local function f(event)\n\t«if event.kind == astral.A.B then\n\t\tone()\n\telseif event.kind == nil then\n\tend\nend\n",
        "local function f(event)\n\tmatch event.kind do\n\tcase astral.A.B then\n\t\tone()\n\tcase nil then\n\tend\nend\n",
    );
    refuses(
        MATCH,
        "«if a == 1 then one() elseif b == 2 then two() end\n",
        "'a'",
    );
    refuses(
        MATCH,
        "«if a == 1 -- why\nthen one() elseif a == 2 then two() end\n",
        "comment",
    );
    assert!(reshaped("«if a == 1 then one() end\n", MATCH).is_none());
    assert!(reshaped("«if a > 1 then one() elseif a == 2 then two() end\n", MATCH).is_none());
}

fn addon(files: &[(&str, &str)]) -> BTreeMap<String, String> {
    files
        .iter()
        .map(|(name, text)| (uri_of(&Path::new(ROOT).join(name)), (*text).to_owned()))
        .collect()
}

/// The files that change when the function at `needle` in `file` moves to `target`.
fn moved(
    files: &[(&str, &str)],
    file: &str,
    needle: &str,
    target: &str,
) -> Result<BTreeMap<String, String>, String> {
    let open = addon(files);
    let path = Path::new(ROOT).join(file);
    let start = open[&uri_of(&path)].find(needle).unwrap();
    let found = offered(&open, &path, Selection { start, end: start })
        .into_iter()
        .find(|proposal| proposal.title.ends_with(target))
        .expect("offered");
    let change = found.outcome?;

    let short = |path: &Path| {
        path.strip_prefix(ROOT)
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };

    Ok(change
        .edits
        .iter()
        .map(|(path, edits)| (short(path), applied(&open[&uri_of(path)], edits)))
        .chain(change.created.map(|(path, text)| (short(&path), text)))
        .collect())
}

const WORDS: &str = "local M = {}\n\nfunction M.other()\n\treturn 1\nend\n\nreturn M\n";

#[test]
fn a_function_moves_to_another_file() {
    let main = "local t = astral.i18n.t\nlocal words = require('lib.words')\n\nlocal LIMIT = 5\n\n-- Counts.\nlocal function count(text)\n\treturn #text > LIMIT and t('MANY') or count(words.other())\nend\n\nprint(count('a'), t('X'), words.other())\n";
    let found = moved(
        &[("main.lua", main), ("lib/words.lua", WORDS)],
        "main.lua",
        "count(text)",
        "lib/words.lua",
    )
    .unwrap();

    assert_eq!(
        found["main.lua"],
        "local t = astral.i18n.t\nlocal words = require('lib.words')\n\nprint(words.count('a'), t('X'), words.other())\n"
    );
    assert_eq!(
        found["lib/words.lua"],
        "local t = astral.i18n.t\nlocal LIMIT = 5\n\nlocal M = {}\n\nfunction M.other()\n\treturn 1\nend\n\n-- Counts.\nfunction M.count(text)\n\treturn #text > LIMIT and t('MANY') or M.count(M.other())\nend\n\nreturn M\n"
    );
}

#[test]
fn a_function_moves_to_a_new_file() {
    let found = moved(
        &[(
            "main.lua",
            "local fn twice(n) return n * 2 end\n\nprint(twice(2))\n",
        )],
        "main.lua",
        "twice(n)",
        "lib/twice.lua",
    )
    .unwrap();

    assert_eq!(
        found["main.lua"],
        "local twice2 = require(\"lib.twice\")\n\nprint(twice2.twice(2))\n"
    );
    assert_eq!(
        found["lib/twice.lua"],
        "local M = {}\n\nfn M.twice(n) return n * 2 end\n\nreturn M\n"
    );
}

#[test]
fn a_moved_function_takes_the_uses_in_other_files_along() {
    let files = [
        (
            "main.lua",
            "local words = require('lib.words')\nprint(words.other())\n",
        ),
        ("lib/words.lua", WORDS),
        ("lib/counts.lua", "local add = 1\n\nreturn { add = add }\n"),
    ];
    let found = moved(&files, "lib/words.lua", "other()", "lib/counts.lua").unwrap();

    assert_eq!(
        found["main.lua"],
        "local words = require('lib.words')\nlocal counts = require(\"lib.counts\")\nprint(counts.other())\n"
    );
    assert_eq!(found["lib/words.lua"], "local M = {}\n\nreturn M\n");
    assert_eq!(
        found["lib/counts.lua"],
        "local add = 1\n\nlocal function other()\n\treturn 1\nend\n\nreturn { add = add, other = other }\n"
    );
}

#[test]
fn a_function_stays_when_its_file_is_needed() {
    let cases = [
        (
            "local cache = {}\nlocal function f() return cache end\nf()\n",
            WORDS,
            "'cache'",
        ),
        (
            "local function other() return 1 end\nother()\n",
            WORDS,
            "another 'other'",
        ),
        (
            "local function f() return 1 end\nf()\n",
            "print(1)\n",
            "gives nothing",
        ),
        (
            "local function f() return 1 end\nf = 2\n",
            WORDS,
            "another value later",
        ),
        (
            "local function f(M) return M end\nf()\n",
            WORDS,
            "'M' for something else",
        ),
    ];

    for (main, words, reason) in cases {
        let needle = if main.contains("other()") {
            "other()"
        } else {
            "f("
        };

        let found = moved(
            &[("main.lua", main), ("lib/words.lua", words)],
            "main.lua",
            needle,
            "lib/words.lua",
        );
        let refused = found.expect_err(main);
        assert!(refused.contains(reason), "{main}: {refused}");
    }

    let circle = moved(
        &[
            ("main.lua", ""),
            (
                "lib/a.lua",
                "local M = {}\nfunction M.f() return 1 end\nfunction M.g() return M.f() end\nreturn M\n",
            ),
            (
                "lib/b.lua",
                "local a = require('lib.a')\nlocal M = {}\nfunction M.h() return a.g() end\nreturn M\n",
            ),
        ],
        "lib/a.lua",
        "f()",
        "lib/b.lua",
    );
    assert!(circle.unwrap_err().contains("load each other"));
}

fn asked(server: &mut Server, message: &Value) -> Value {
    let mut output = Vec::new();
    server.handle(message, &mut output);
    let text = String::from_utf8(output).unwrap();

    serde_json::from_str(text.rsplit("\r\n\r\n").next().unwrap()).unwrap()
}

#[test]
fn the_editor_gets_edits_reasons_and_new_files() {
    let mut server = Server::new(compile, "test");
    let uri = |file: &str| uri_of(&Path::new(ROOT).join(file));
    let main = "local function twice(n)\n\treturn n * 2\nend\nprint(twice(2))\n";

    asked(
        &mut server,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "capabilities": {
                "textDocument": { "codeAction": { "disabledSupport": true } },
                "workspace": { "workspaceEdit": { "resourceOperations": ["create"] } },
            },
            "initializationOptions": { "publishDiagnostics": false, "renamesNewNames": true },
        } }),
    );

    for (file, text) in [("manifest.toml", ""), ("main.lua", main)] {
        server.handle(
            &json!({ "jsonrpc": "2.0", "method": "textDocument/didOpen", "params": { "textDocument": { "uri": uri(file), "text": text } } }),
            &mut Vec::new(),
        );
    }

    let mut actions = |line: usize, from: usize, to: usize, only: &str| {
        asked(
            &mut server,
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "textDocument/codeAction", "params": {
                "textDocument": { "uri": uri("main.lua") },
                "range": { "start": { "line": line, "character": from }, "end": { "line": line, "character": to } },
                "context": { "diagnostics": [], "only": [only] },
            } }),
        )["result"]
            .clone()
    };

    let named = actions(1, 8, 13, "refactor");
    assert_eq!(named[0]["title"], NAME);
    assert_eq!(named[0]["kind"], "refactor.extract");
    assert_eq!(named[0]["command"]["command"], "astral.renameAt");
    assert_eq!(
        named[0]["command"]["arguments"],
        json!([uri("main.lua"), { "line": 1, "character": 7 }])
    );
    assert_eq!(actions(1, 8, 13, "refactor.inline"), json!([]));
    assert_eq!(actions(1, 8, 13, "quickfix"), json!([]));

    let moved = actions(0, 16, 16, "refactor.move");
    let steps = &moved[0]["edit"]["documentChanges"];
    assert_eq!(
        steps[0],
        json!({ "kind": "create", "uri": uri("lib/twice.lua") })
    );
    assert_eq!(
        steps[1]["edits"][0]["newText"],
        "local M = {}\n\nfunction M.twice(n)\n\treturn n * 2\nend\n\nreturn M\n"
    );
    assert_eq!(steps[2]["textDocument"]["uri"], uri("main.lua"));

    let refused = actions(3, 0, 15, "refactor.extract");
    assert_eq!(refused[0]["title"], NAME);
}
