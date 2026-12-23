use std::ffi::CStr;

use astral_lua::api::{self as lua, CFunction, LuaState};
use astral_lua::{fn_keyword, match_sugar};

const LIBRARIES: [(&CStr, CFunction); 3] = [
    (c"_G", lua::luaopen_base),
    (c"table", lua::luaopen_table),
    (c"string", lua::luaopen_string),
];

fn run(script: &str) -> Result<String, String> {
    let desugared = fn_keyword::desugar(script.as_bytes());
    let state: *mut LuaState = unsafe { lua::luaL_newstate() };
    for (name, open) in LIBRARIES {
        unsafe {
            lua::luaL_requiref(state, name.as_ptr(), open, 1);
            lua::lua_settop(state, 0);
        }
    }
    let status = unsafe {
        let status = lua::luaL_loadbufferx(
            state,
            desugared.as_ptr().cast(),
            desugared.len(),
            c"=match".as_ptr(),
            c"t".as_ptr(),
        );
        if status == lua::OK {
            lua::lua_pcallk(state, 0, 1, 0, 0, std::ptr::null())
        } else {
            status
        }
    };
    let mut length = 0;
    let text = unsafe { lua::luaL_tolstring(state, -1, &mut length) };
    let message =
        String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(text.cast::<u8>(), length) })
            .into_owned();
    unsafe { lua::lua_close(state) };
    if status == lua::OK {
        Ok(message)
    } else {
        Err(message)
    }
}

const EVENTS: &str = r#"
local fn describe(event)
	match event do
	case { type = "MESSAGE_CREATE", author, content } then
		return author.name .. ": " .. content
	case { type = "TYPING_START", user_id } then
		if user_id == 1 then
			return "you are typing"
		end
		return "someone is typing"
	case "ping", "pong" then
		return "game"
	case { channel_id } then
		local fn label(id) return "channel " .. id end
		return label(channel_id)
	case _ then
		return "other"
	end
end

local results = {
	describe({ type = "MESSAGE_CREATE", author = { name = "adrian" }, content = "hi" }),
	describe({ type = "TYPING_START", user_id = 1 }),
	describe({ type = "TYPING_START", user_id = 2 }),
	describe("pong"),
	describe({ channel_id = "7" }),
	describe({ type = "MESSAGE_CREATE", author = { name = "x" } }),
	describe(42),
}
return table.concat(results, "|")
"#;

#[test]
fn match_runs_the_first_arm_whose_pattern_fits() {
    assert_eq!(
        run(EVENTS),
        Ok("adrian: hi|you are typing|someone is typing|game|channel 7|other|other".to_owned())
    );
}

#[test]
fn match_keeps_lines_so_errors_point_at_the_source() {
    let script = "local x = 1\nmatch x do\ncase 1 then\n\terror(\"boom\")\nend\n";
    let failed = run(script).unwrap_err();
    assert!(failed.contains(":4:"), "{failed}");
}

#[test]
fn match_with_no_arm_matching_does_nothing() {
    assert_eq!(
        run("local seen = \"none\"\nmatch 5 do\ncase 1 then seen = \"one\"\nend\nreturn seen"),
        Ok("none".to_owned())
    );
}

#[test]
fn nested_matches_use_their_own_subject() {
    let script = "match { kind = \"a\", inner = 2 } do\ncase { kind = \"a\", inner } then\n\tmatch inner do\n\tcase 2 then return \"two\"\n\tend\nend\nreturn \"none\"";
    assert_eq!(run(script), Ok("two".to_owned()));
}

#[test]
fn field_values_and_cases_can_be_any_expression() {
    let script = "local kinds = { create = \"MESSAGE_CREATE\" }\nlocal limit = 3\nlocal fn check(event)\n\tmatch event do\n\tcase { type = kinds.create, content } then return content\n\tcase limit + 1 then return \"four\"\n\tend\nend\nreturn check({ type = \"MESSAGE_CREATE\", content = \"hi\" }) .. check(4)";
    assert_eq!(run(script), Ok("hifour".to_owned()));
}

#[test]
fn names_called_match_are_left_alone() {
    let script = "local match = string.match\nlocal found = (\"abc\"):match(\"b\")\nreturn match(\"xyz\", \"y\") .. found";
    assert_eq!(run(script), Ok("yb".to_owned()));
}

#[test]
fn a_bad_pattern_is_reported() {
    let failed = match_sugar::check("match x do\ncase { a + 1 } then\nend\n").unwrap_err();
    assert!(match_sugar::check("match x do\ncase then\nend\n").is_err());
    assert!(failed.contains("not a field pattern"), "{failed}");
}

#[test]
fn a_defer_block_inside_an_arm_does_not_end_the_match() {
    let script = r#"
local log = {}
local fn note(kind)
	match kind do
	case "one" then defer table.insert(log, "deferred") end table.insert(log, "one")
	case "two" then
		defer
			table.insert(log, "later")
		end
		table.insert(log, "two")
	end
	table.insert(log, "after")
end
note("one")
note("two")
return table.concat(log, " ")
"#;

    assert_eq!(
        run(script).as_deref(),
        Ok("one deferred after two later after")
    );
}
