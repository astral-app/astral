use astral_core::plugins::package::ApiVersion;
use astral_lint::flow::sdk::Sdk;
use astral_tools::api_breaks::{
    Break, Change, Plugin, State, affected, breaks, uses, without_other_names,
};

const LIBRARY: &str = "---@enum astral.Shape
local Shape = {
\tCircle = \"circle\",
\tSquare = \"square\",
}
astral.Shape = Shape

---@class astral.Node
---@field id string
---@field color string
local Node = {}

---@param emoji string
---@param size? number
---@return string
function Node:react(emoji, size) end

---@param title string
---@param options? { icon: string | number, size: number }
---@return astral.Node
function astral.ui.toast(title, options) end

---@param key string
---@return string
function astral.storage.get(key) end
";

const PERMISSIONS: &str = "[permissions]\n\"astral.storage.get\" = \"storage\"\n";

fn after(replaced: &[(&str, &str)]) -> Vec<Change> {
    let head = replaced
        .iter()
        .fold(LIBRARY.to_owned(), |text, (from, to)| {
            assert!(text.contains(from), "{from}");
            text.replace(from, to)
        });

    breaks(
        &Sdk::parse(LIBRARY),
        &Sdk::parse(&head),
        PERMISSIONS,
        PERMISSIONS,
    )
    .into_iter()
    .map(|found| found.change)
    .collect()
}

#[test]
fn another_name_for_the_same_type_is_not_a_break() {
    let before = "---@alias astral.Snowflake string
---@param id string
---@param guild? astral.Snowflake
function astral.discord.user(id, guild) end
";
    let after = "---@alias astral.Snowflake string
---@alias astral.UserId astral.Snowflake
---@param id astral.UserId
---@param guild? astral.UserId
function astral.discord.user(id, guild) end
";
    let sdk = |text: &str| Sdk::parse(&without_other_names(text));

    assert_eq!(breaks(&sdk(before), &sdk(after), "", ""), []);
}

#[test]
fn compatible_changes_are_not_breaks() {
    assert_eq!(after(&[]), []);
    assert_eq!(
        after(&[
            (
                "---@param key string\n",
                "---@param name string | number\n---@param fallback? any\n"
            ),
            ("get(key)", "get(name, fallback)"),
        ]),
        []
    );
}

#[test]
fn a_second_result_is_not_a_break() {
    assert_eq!(
        after(&[(
            "---@return string\nfunction astral.storage.get",
            "---@return string\n---@return string? reason\nfunction astral.storage.get"
        )]),
        []
    );
}

#[test]
fn typing_a_parameter_for_the_first_time_is_not_a_break() {
    let untyped = LIBRARY.replace("---@param key string\n", "");
    let found = breaks(
        &Sdk::parse(&untyped),
        &Sdk::parse(LIBRARY),
        PERMISSIONS,
        PERMISSIONS,
    );

    assert_eq!(found, []);
}

#[test]
fn an_options_table_may_gain_optional_fields_or_a_name() {
    let inline = "{ icon: string | number, size: number }";
    let class = "---@class astral.ToastOptions\n---@field icon string | number\n---@field size number\n---@field tint? string\nlocal ToastOptions = {}\n\n---@param title string\n---@param options";
    let named = [
        (inline, "astral.ToastOptions"),
        ("---@param title string\n---@param options", class),
    ];
    assert_eq!(after(&named), []);
    assert_eq!(
        after(&[(
            inline,
            "{ icon: string | number, size: number, tint: string? }"
        )]),
        []
    );
    assert_eq!(
        after(&[(
            inline,
            "{ icon: string | number, size: number, tint: string }"
        )])
        .len(),
        1
    );
    assert_eq!(after(&[(inline, "{ icon: string | number }")]).len(), 1);
}

#[test]
fn finds_every_kind_of_break() {
    assert_eq!(
        after(&[("function astral.storage.get(key) end", "")]),
        [Change::Removed]
    );
    assert_eq!(
        after(&[("get(key)", "get()")]),
        [Change::ParamRemoved("key".into())]
    );
    assert_eq!(
        after(&[("---@param size? number", "---@param size number")]),
        [Change::ParamRequired("size".into())]
    );
    assert_eq!(
        after(&[("---@param emoji string", "---@param emoji number")]),
        [Change::ParamKind {
            param: "emoji".into(),
            before: "string".into(),
            after: "number".into()
        }]
    );
    assert_eq!(
        after(&[(
            "---@return string\nfunction astral.storage",
            "---@return string?\nfunction astral.storage"
        )]),
        [Change::Returns {
            before: "string".into(),
            after: "string?".into()
        }]
    );
    assert_eq!(
        after(&[("\tSquare = \"square\",\n", "")]),
        [Change::MemberRemoved("Square".into())]
    );
    assert_eq!(
        after(&[("---@field color string\n", "")]),
        [Change::FieldRemoved("color".into())]
    );

    let sdk = Sdk::parse(LIBRARY);
    let moved = PERMISSIONS.replace("\"storage\"", "\"files\"");
    assert_eq!(
        breaks(&sdk, &sdk, PERMISSIONS, &moved),
        [Break {
            name: "astral.storage.get".into(),
            change: Change::PermissionChanged {
                before: "storage".into(),
                after: "files".into()
            }
        }]
    );
}

fn broken(name: &str, change: Change) -> Break {
    Break {
        name: name.into(),
        change,
    }
}

fn lines(source: &str, change: &Break) -> Vec<usize> {
    uses(source, std::slice::from_ref(change), &Sdk::parse(LIBRARY))
        .iter()
        .map(|used| used.line)
        .collect()
}

#[test]
fn names_the_line_that_uses_a_break() {
    let removed = broken("astral.storage.get", Change::Removed);
    let source = "-- astral.storage.get(1)\nlocal text = \"astral.storage.get(1)\"\n\nprint(astral.storage.get('a'))\n";
    assert_eq!(lines(source, &removed), [4]);

    let method = broken("astral.Node:react", Change::Removed);
    assert_eq!(lines("local n = 1\nn:react('a')\n", &method), [2]);

    let member = broken("astral.Shape", Change::MemberRemoved("Square".into()));
    let aliased = "local Shape = astral.Shape\nprint(Shape.Circle)\nprint(Shape.Square)\nprint(astral.Shape.Square)\n";
    assert_eq!(lines(aliased, &member), [3, 4]);
}

#[test]
fn an_adapted_plugin_passes_and_a_released_one_is_only_listed() {
    let sdk = Sdk::parse(LIBRARY);
    let changed = [broken(
        "astral.storage.get",
        Change::ParamRequired("fallback".into()),
    )];

    let plugin = |min_api| Plugin {
        id: "astral.demo".into(),
        min_api,
        sources: vec![("main.lua".into(), "astral.storage.get('a')".into())],
    };

    let head = ApiVersion::new(0, 11, 0);

    let states = |current: &[Plugin], released: &[Plugin], breaks: &[Break]| {
        affected(breaks, &sdk, current, released, head)
            .iter()
            .map(|row| row.state)
            .collect::<Vec<_>>()
    };

    let old = plugin(ApiVersion::new(0, 10, 0));
    let adapted = plugin(head);

    assert_eq!(
        states(std::slice::from_ref(&old), &[], &changed),
        [State::Broken]
    );
    assert_eq!(states(std::slice::from_ref(&adapted), &[], &changed), []);
    assert_eq!(states(&[], &[old], &changed), [State::Installed]);
    assert_eq!(
        states(
            &[adapted],
            &[],
            &[broken("astral.storage.get", Change::Removed)]
        ),
        [State::Broken]
    );
}
