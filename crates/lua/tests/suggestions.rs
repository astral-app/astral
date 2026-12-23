use astral_lua::host::suggestions::with_api_hint;

#[test]
fn a_nil_call_names_the_api_that_was_meant() {
    assert_eq!(
        with_api_hint("main.lua:3: attempt to call a nil value (field 'tosat')\nstack traceback:"),
        "main.lua:3: attempt to call a nil value (field 'tosat'); did you mean 'toast'?\nstack traceback:"
    );
}

#[test]
fn an_api_this_client_lacks_and_other_errors_stay_as_they_are() {
    for message in [
        "main.lua:3: attempt to call a nil value (field 'toast')",
        "main.lua:3: attempt to index a nil value (field 'hovercraft')",
        "main.lua:3: attempt to index a nil value (local 'tosat')",
        "plain failure",
    ] {
        assert_eq!(with_api_hint(message), message);
    }
}
