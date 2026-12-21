use astral_tools_checks::sdk_wit::{apply, blocks, parse, stray_definitions};

const WIT: &str = "package astral:plugin@0.1.0;

interface lua {
	resource table;
}

interface callbacks {
	resource handler {
		call: func(event: string) -> bool;
	}
}

interface clock {
	use callbacks.{handler};

	/// How a time is shown.
	enum style { short-form, long-form }

	record format-options {
		/// The style to use.
		style: option<style>,
		zones: list<string>,
	}

	/// Milliseconds since the epoch.
	now-ms: func() -> s64;
	watch: func(handler: borrow<handler>, every-ms: option<u32>) -> s64;
	format: func(options: option<format-options>) -> option<string>;
}

interface clock-zone {
	names: func() -> list<string>;
}
";

#[test]
fn wit_becomes_luals_blocks() {
    let generated = blocks(&parse(WIT).unwrap());
    let clock = &generated["clock"];

    assert_eq!(
        clock,
        "astral.clock = {}
---@alias astral.Style \"short_form\"|\"long_form\"
---@class astral.FormatOptions
---@field style? astral.Style The style to use.
---@field zones string[]
---Milliseconds since the epoch.
---@return integer
function astral.clock.now_ms() end
---@param handler fun(event: string): boolean
---@param every_ms? integer
---@return integer
function astral.clock.watch(handler, every_ms) end
---@param options? astral.FormatOptions
---@return string?
function astral.clock.format(options) end
astral.clock.zone = {}
---@return string[]
function astral.clock.zone.names() end"
    );
}

#[test]
fn apply_replaces_only_the_owned_block() {
    let generated = blocks(&parse(WIT).unwrap());
    let library = "astral.before = {}\nfunction astral.before.x() end\n\nastral.clock = {}\nfunction astral.clock.old() end\n\nastral.after = {}\n";
    let written = apply(library, &generated).unwrap();

    assert!(
        written.starts_with(
            "astral.before = {}\nfunction astral.before.x() end\n\nastral.clock = {}\n"
        )
    );
    assert!(!written.contains("astral.clock.old"));
    assert!(written.ends_with("function astral.clock.zone.names() end\n\nastral.after = {}\n"));
    assert!(stray_definitions(&written, &generated).is_empty());
}

#[test]
fn functions_outside_the_block_are_strays() {
    let generated = blocks(&parse(WIT).unwrap());
    let library = "astral.clock = {}\n\nfunction astral.clock.extra() end\n".to_string();
    let written = apply(&library, &generated).unwrap();

    assert_eq!(
        stray_definitions(&written, &generated),
        vec!["function astral.clock.extra() end"]
    );
}

#[test]
fn a_library_without_the_block_is_an_error() {
    let generated = blocks(&parse(WIT).unwrap());

    assert!(
        apply("astral.other = {}\n", &generated)
            .unwrap_err()
            .contains("astral.clock = {}")
    );
}
