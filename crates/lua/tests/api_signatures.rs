use std::collections::BTreeSet;

use astral_lua::plugins::api_signatures::{Param, Signature, library, parse};

fn kinds(names: &[&'static str]) -> Option<BTreeSet<&'static str>> {
    Some(names.iter().copied().collect())
}

fn param(name: &str, names: Option<&[&'static str]>) -> Param {
    Param {
        name: name.to_owned(),
        kinds: names.and_then(kinds),
    }
}

#[test]
fn reads_params_aliases_classes_and_functions() {
    let parsed = parse(
        "---@alias astral.Id string\n\
         ---@alias astral.Mode\n\
         ---| \"a\"\n\
         ---| \"b\"\n\
         ---@class astral.Options\n\
         ---@param id astral.Id\n\
         ---@param mode astral.Mode\n\
         ---@param options? astral.Options\n\
         ---@param format fun(text: string): astral.Run[]\n\
         ---@param kind \"x\" | \"y\"\n\
         ---@param value T\n\
         ---@param ... any\n\
         function astral.thing.call(id, mode, options, format, kind, value, ...) end\n\
         ---@param skipped string\n\
         local other = 1\n\
         ---@return boolean done\n\
         function astral.thing.bare() end\n",
    );

    assert_eq!(
        parsed,
        [
            Signature {
                path: "thing.call".into(),
                params: vec![
                    param("id", Some(&["string"])),
                    param("mode", Some(&["string"])),
                    param("options", Some(&["nil", "table"])),
                    param("format", Some(&["function"])),
                    param("kind", Some(&["string"])),
                    param("value", None),
                ],
                returns: None,
            },
            Signature {
                path: "thing.bare".into(),
                params: Vec::new(),
                returns: kinds(&["boolean"]),
            },
        ]
    );
}

#[test]
fn the_sdk_library_parses_every_documented_function() {
    let signatures = library();
    let announce = signatures
        .iter()
        .find(|signature| signature.path == "ui.announce")
        .expect("ui.announce");
    let privacy = signatures
        .iter()
        .find(|signature| signature.path == "ui.privacy_screen")
        .expect("ui.privacy_screen");

    assert!(signatures.len() > 200);
    assert_eq!(announce.params, [param("text", Some(&["string"]))]);
    assert_eq!(privacy.params, [param("on", Some(&["boolean"]))]);
}

#[test]
fn an_undocumented_argument_keeps_its_place() {
    let parsed = parse(
        "---@param options? table\n\
         function astral.thing.change(callback, options) end\n",
    );

    assert_eq!(
        parsed[0].params,
        [
            param("callback", None),
            param("options", Some(&["nil", "table"])),
        ]
    );
}
