use astral_pluto_vm::{Kind, Marks, Str, Value, Vm};

fn vm_with_secret() -> Vm {
    let mut vm = Vm::new();
    let secret = Str::with_marks(&Str::from("hello world"), Marks::MESSAGE);
    let account = Str::with_marks(&Str::from("me"), Marks::ACCOUNT);
    vm.set_global("secret", Value::Str(secret));
    vm.set_global("account", Value::Str(account));
    vm
}

fn marks_in(vm: &mut Vm, source: &str) -> Marks {
    let results = match vm.run(source.as_bytes(), "=marks") {
        Ok(results) => results,
        Err(error) => panic!("{source}: {}", astral_pluto_vm::display(&error.value())),
    };

    match results[0].kind() {
        Kind::Str(text) => Str::marks(&text),
        _ => panic!("{source}: gave no string"),
    }
}

#[test]
fn text_made_from_marked_text_is_marked() {
    for expression in [
        "secret",
        "secret .. '!'",
        "'<' .. secret .. '>' .. 1",
        "secret:sub(1, 3)",
        "secret:upper()",
        "secret:rep(2)",
        "secret:reverse()",
        "string.format('%s and %q', 1, secret)",
        "(secret:gsub('o', '0'))",
        "(('x'):gsub('x', secret))",
        "(('x'):gsub('x', function() return secret end))",
        "(('x'):gsub('x', { x = secret }))",
        "string.format('%s', setmetatable({}, { __tostring = function() return secret end }))",
        "string.format('%q %s', 'x', setmetatable({}, { __tostring = function() return secret end }))",
        "secret:match('%w+')",
        "secret:gmatch('%w+')()",
        "table.concat({ 'a', secret, 'b' }, ',')",
        "table.concat({ 'a', 'b' }, secret)",
        "secret:split(' ')[2]",
        "tostring(secret)",
        "string.pack('s1', secret)",
        "string.unpack('s1', string.pack('s1', secret))",
        "$'{secret}!'",
        "select(2, pcall(function() return secret .. '?' end))",
        "({ inner = { secret } }).inner[1] .. ''",
        "coroutine.wrap(function(text) return text .. '.' end)(secret)",
    ] {
        assert_eq!(
            marks_in(&mut vm_with_secret(), &format!("return {expression}")),
            Marks::MESSAGE,
            "{expression}"
        );
    }
}

#[test]
fn marks_add_up() {
    assert_eq!(
        marks_in(&mut vm_with_secret(), "return account .. secret"),
        Marks::MESSAGE | Marks::ACCOUNT
    );
}

#[test]
fn other_text_stays_unmarked() {
    for source in [
        "local a = 'x' local b = secret .. a return a",
        "local n = #secret return n .. ''",
        "secret:upper() return ('x'):upper()",
        "return pcall(function(text) kept = ('x'):upper() end, secret) and kept",
        "pcall(error, secret) return ('x'):rep(3)",
        "local t = { [secret] = 'plain' } return t['hello world']",
        "return secret == 'hello world' and ('y' .. 1)",
        "for word in secret:gmatch('%w+') do last = ('z'):upper() end return last",
    ] {
        assert_eq!(
            marks_in(&mut vm_with_secret(), source),
            Marks::NONE,
            "{source}"
        );
    }
}

#[test]
fn marks_do_not_change_what_text_equals() {
    let plain = Str::from("same");
    let marked = Str::with_marks(&plain, Marks::ACCOUNT);

    assert!(plain == marked);
    assert_eq!(Str::table_hash(&plain), Str::table_hash(&marked));
    assert_eq!(Str::marks(&plain), Marks::NONE);
}
