use astral_pluto_vm::origins::{self, Arrival, Input, Note, Operation};
use astral_pluto_vm::{Kind, Origin, Str, Value, Vm};

fn vm_with_content() -> Vm {
    origins::start(|chunk| chunk == "astral");
    let mut vm = Vm::new();

    for (name, text) in [("content", "hello world"), ("prefix", "Re: ")] {
        let arrived = origins::arrived(
            &Str::from(text),
            &Arrival {
                kind: "event",
                label: "MESSAGE_CREATE",
                field: Some(name),
                happened: true,
                saved: Origin::NONE,
            },
        );
        vm.set_global(name, Value::Str(arrived));
    }

    vm
}

fn note_of(vm: &mut Vm, source: &str) -> Option<Note> {
    let results = vm
        .run(source.as_bytes(), "=followed")
        .unwrap_or_else(|error| panic!("{source}: {}", astral_pluto_vm::display(&error.value())));

    match results.first().map(Value::kind) {
        Some(Kind::Str(text)) => origins::note(Str::origin(&text).id()),
        _ => panic!("{source}: gave no string"),
    }
}

fn sources(note: &Note) -> Vec<String> {
    let mut waiting = vec![note.clone()];
    let mut found = Vec::new();

    while let Some(note) = waiting.pop() {
        if let (Operation::Outside { .. }, Some(field)) = (&note.operation, &note.field) {
            found.push(field.to_string());
        }

        waiting.extend(note.inputs.iter().filter_map(|input| match input {
            Input::Followed { note, .. } => origins::note(*note),
            _ => None,
        }));
    }

    found.sort();
    found.dedup();
    found
}

#[test]
fn text_made_from_followed_text_leads_back_to_it() {
    for expression in [
        "content",
        "content .. '!'",
        "'<' .. content .. '>' .. 1.5",
        "content:sub(1, 3)",
        "content:sub(1, 1)",
        "content:upper()",
        "content:rep(2)",
        "string.format('%s and %q', 1, content)",
        "(content:gsub('o', '0'))",
        "(('x'):gsub('x', content))",
        "(('x'):gsub('x', function() return content end))",
        "(('x'):gsub('x', { x = content }))",
        "content:match('%w+')",
        "content:gmatch('%w+')()",
        "table.concat({ 'a', content, 'b' }, ',')",
        "content:split(' ')[2]",
        "tostring(content)",
        "$'{content}!'",
        "select(2, pcall(function() return content .. '?' end))",
        "coroutine.wrap(function(text) return text .. '.' end)(content)",
    ] {
        let mut vm = vm_with_content();
        let note = note_of(&mut vm, &format!("return {expression}"))
            .unwrap_or_else(|| panic!("{expression}: no note"));
        assert_eq!(sources(&note), ["content"], "{expression}");
    }
}

#[test]
fn a_loop_over_followed_text_is_followed() {
    let mut vm = vm_with_content();
    let source = "local words = {}\nfor word in content:gmatch('%w+') do\n\twords[#words + 1] = word\nend\nreturn table.concat(words, '-')";
    let note = note_of(&mut vm, source).expect("a note");
    assert_eq!(sources(&note), ["content"]);
    assert_eq!(note.place.expect("a place").line, 5);
}

#[test]
fn other_text_has_no_note() {
    for source in [
        "return 'plain' .. ' text'",
        "content:upper() return ('x'):upper()",
        "return pcall(function(text) kept = ('x'):upper() end, content) and kept",
        "return type(content)",
        "return content == 'hello world' and ('y' .. 'z')",
    ] {
        let mut vm = vm_with_content();
        assert!(note_of(&mut vm, source).is_none(), "{source}");
    }
}

#[test]
fn a_join_keeps_its_line_and_its_pieces_in_order() {
    let mut vm = vm_with_content();
    let note = note_of(
        &mut vm,
        "local count = 3\n\nreturn prefix .. content .. ' x' .. count",
    )
    .expect("a note");
    let place = note.place.clone().expect("a place");
    assert_eq!((&*place.chunk, place.line), ("followed", 3));
    assert_eq!(note.operation, Operation::Join);
    assert!(matches!(
        &*note.inputs,
        [
            Input::Followed { length: 4, .. },
            Input::Followed { length: 11, .. },
            Input::Plain(_),
            Input::Number(_)
        ]
    ));
    assert_eq!(sources(&note), ["content", "prefix"]);
}

#[test]
fn text_made_of_bytes_and_numbers_says_so() {
    let mut vm = vm_with_content();
    let bytes = note_of(&mut vm, "return string.char(content:byte(1, 5))").expect("a note");
    assert_eq!(bytes.operation, Operation::Bytes);
    assert!(sources(&bytes).is_empty());

    let number = note_of(&mut vm, "return tostring(12)").expect("a note");
    assert!(matches!(&*number.inputs, [Input::Number(text)] if &*text.kept == b"12"));
}

#[test]
fn doing_the_same_again_makes_no_new_note() {
    let mut vm = vm_with_content();
    note_of(
        &mut vm,
        "show = function() return prefix .. content end return show()",
    );
    let before = origins::kept();
    note_of(&mut vm, "return show()");
    assert_eq!(origins::kept(), before);
}

#[test]
fn old_notes_make_room() {
    let mut vm = vm_with_content();
    let note = note_of(
        &mut vm,
        "local last for index = 1, 200000 do last = 'n' .. index end return last",
    )
    .expect("the newest note");
    assert_eq!(&*note.text.kept, b"n200000");
    let kept = origins::kept();
    assert!(kept.made > 200_000 && kept.notes < 200_000, "{kept:?}");
    assert!(origins::note(1).is_none());
}

#[test]
fn nothing_is_noted_while_it_is_off() {
    origins::stop();
    let mut vm = Vm::new();
    assert!(note_of(&mut vm, "return 'a' .. 1").is_none());
    assert_eq!(origins::kept().notes, 0);
}
