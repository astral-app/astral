use astral_site::luals::{parse_library, read_type};

const LIBRARY: &str = r#"---@meta astral

---@alias astral.Mode
---| "fast" # skips the check
---| "safe"

---@class astral.Color
---@field red integer
---@field alpha? number
local Color = {}

---@param alpha number
---@return astral.Color
function Color:with_alpha(alpha) end

---@enum astral.Kind
local Kind = {
	Author = "author", -- the message author
	["Reply"] = "reply",
}

---The UI.
astral.ui = {}

---Shows a toast. Needs `ui.toasts`.
---@param title string
---@param content? string the body
---@param done fun(result: { ok: boolean }, code: integer)
---@return integer red, integer green
function astral.ui.toast(title, content, done, extra) end

---@type integer
astral.ui.version = 3
"#;

#[test]
fn types_keep_spaces_inside_brackets_and_after_separators() {
    assert_eq!(
        read_type("fun(a: string, b: integer): boolean the rest"),
        (
            "fun(a: string, b: integer): boolean".into(),
            "the rest".into()
        )
    );
    assert_eq!(
        read_type("string | nil note"),
        ("string | nil".into(), "note".into())
    );
    assert_eq!(
        read_type(r#""a b" quoted"#),
        (r#""a b""#.into(), "quoted".into())
    );
}

#[test]
fn reads_namespaces_functions_classes_enums_and_aliases() {
    let library = parse_library(LIBRARY, "astral.lua");

    let ui = &library.namespaces[0];
    assert_eq!(ui.name, "astral.ui");
    assert_eq!(ui.doc, "The UI.");
    assert_eq!(ui.fields[0].name, "version");
    assert_eq!(ui.fields[0].kind, "integer");

    let toast = &ui.functions[0];
    assert_eq!(toast.name, "astral.ui.toast");
    assert_eq!(toast.doc, "Shows a toast. Needs `ui.toasts`.");
    let names: Vec<&str> = toast
        .params
        .iter()
        .map(|param| param.name.as_str())
        .collect();
    assert_eq!(names, ["title", "content", "done", "extra"]);
    assert!(toast.params[1].optional);
    assert_eq!(toast.params[1].doc, "the body");
    assert_eq!(
        toast.params[2].kind,
        "fun(result: { ok: boolean }, code: integer)"
    );
    assert_eq!(toast.params[3].kind, "any");
    assert_eq!(toast.returns.len(), 2);
    assert_eq!(toast.returns[1].name.as_deref(), Some("green"));

    let color = &library.classes[0];
    assert_eq!(color.name, "astral.Color");
    assert_eq!(color.fields.len(), 2);
    assert!(color.fields[1].optional);
    assert_eq!(color.methods[0].name, "Color:with_alpha");
    assert!(color.methods[0].method);

    let kind = &library.enums[0];
    assert_eq!(kind.members[0].key, "Author");
    assert_eq!(kind.members[0].value, "\"author\"");
    assert_eq!(kind.members[0].doc, "the message author");
    assert_eq!(kind.members[1].key, "Reply");

    let mode = &library.aliases[0];
    assert_eq!(mode.name, "astral.Mode");
    assert_eq!(mode.variants[0].value, "\"fast\"");
    assert_eq!(mode.variants[0].doc, "skips the check");
}

#[test]
fn a_function_without_a_table_belongs_to_the_globals() {
    let library = parse_library(
        "---Reads a number.\n---@param value any\n---@return number|nil\nfunction tonumber(value) end\n",
        "pluto.lua",
    );

    let [globals] = library.namespaces.as_slice() else {
        panic!("one namespace");
    };

    assert_eq!(globals.name, "_G");
    assert_eq!(globals.functions[0].name, "tonumber");
    assert_eq!(globals.functions[0].doc, "Reads a number.");
}
