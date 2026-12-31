use std::path::PathBuf;

use astral_core::lua::host;
use astral_core::lua::pins::{self, Call, Function, Target};
use astral_phone::pinned::{Made, Pinned, make, write_test};
use astral_phone::{Setup, Simulator};
use serde_json::{Value, json};

const PLUGIN: &str = "studio.pinned";
const NOW_MS: f64 = 1_790_000_000_000.0;
const HELPER: &str = "local text = {}\nlocal calls = 0\n\nfn text.clean(value, options)\n\tcalls += 1\n\tlocal trimmed = value:strip()\n\tlocal shown = trimmed:upper()\n\treturn shown .. options.mark\nend\n\nreturn text\n";
const MAIN: &str = "local text = require(\"lib.text\")\nlocal fn doubled(count)\n\tlocal twice = count * 2\n\tastral.storage.set(\"twice\", twice)\n\treturn twice\nend\nastral.state.go = fn()\n\ttext.clean(\"  hello \", { mark = \"!\", token = \"abc\" })\n\tdoubled(4)\nend\n";

struct Probe {
    simulator: Simulator,
    root: PathBuf,
}

impl Probe {
    fn start(name: &str, helper: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("astral-pinned-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("plugins").join(PLUGIN);
        std::fs::create_dir_all(folder.join("lib")).expect("a folder");
        std::fs::write(
            root.join("settings.toml"),
            "[astral]\ndeveloper-mode = true\n",
        )
        .expect("settings");
        std::fs::write(
            folder.join("manifest.toml"),
            format!(
                "schema = 1\nid = \"{PLUGIN}\"\nname = \"Pinned\"\nversion = \"1.0.0\"\ndescription = \"Cleans text.\"\nmain = \"main.lua\"\npermissions = [\"storage\"]\n\n[[authors]]\nname = \"adrian\"\nid = \"224617799434108928\"\n"
            ),
        )
        .expect("a manifest");
        std::fs::write(folder.join("lib/text.lua"), helper).expect("a module");
        std::fs::write(folder.join("main.lua"), MAIN).expect("a plugin");
        let setup: Setup = serde_json::from_value(json!({
            "root": root.to_string_lossy(), "version": "9.0.0", "now_ms": NOW_MS, "scene": "lounge",
        }))
        .expect("a setup");
        let mut simulator = Simulator::start(setup, |_| Value::Null).expect("a phone");
        simulator.boot();
        simulator.tick(NOW_MS);

        Self { simulator, root }
    }

    fn pin(&mut self, chunk: &str, function: &Function) -> Result<Call, String> {
        pins::wait_for(chunk.to_owned(), function.line, function.parameters.clone());
        assert_eq!(pins::caught(), None);
        assert_eq!(host::eval(PLUGIN, "astral.state.go()"), "");
        self.simulator.tick(NOW_MS + 50.0);
        let caught = pins::caught().expect("a call");
        pins::stop_waiting();

        caught
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn helper_target() -> Target {
    Target {
        chunk: format!("{PLUGIN}/lib.text"),
        name: "text.clean".to_owned(),
        which: 0,
    }
}

fn pinned(target: Target, call: Call) -> Pinned {
    Pinned {
        plugin: PLUGIN.to_owned(),
        target,
        arguments: call.arguments,
        is_shared: false,
    }
}

fn code_of(made: &Made) -> Vec<&str> {
    made.returned
        .iter()
        .filter_map(|returned| returned.code.as_deref())
        .collect()
}

fn value_on(made: &Made, line: usize, name: &str) -> Option<String> {
    made.values
        .iter()
        .find(|values| values.line == line)?
        .values
        .iter()
        .find(|value| value.name == name)
        .map(|value| value.value.clone())
}

#[test]
fn a_call_of_a_text_helper_is_made_again_after_an_edit() {
    let mut probe = Probe::start("helper", HELPER);
    let functions = pins::functions(HELPER);
    assert_eq!(functions.len(), 1);
    assert_eq!(functions[0].name, "text.clean");
    let target = helper_target();
    let call = probe.pin(&target.chunk, &functions[0]).expect("a pin");
    assert_eq!(call.arguments[0].code, "\"  hello \"");
    assert!(call.arguments[1].code.contains("token = \"abc\""));
    assert!(!call.arguments[1].shared.contains("abc"));
    assert_eq!(call.state["calls"], "0");

    let pinned = pinned(target, call);
    let made = make(&pinned).expect("a call");
    assert_eq!(made.error, None);
    assert_eq!(code_of(&made), ["\"HELLO!\""]);
    assert_eq!(value_on(&made, 6, "trimmed").as_deref(), Some("\"hello\""));

    let test = write_test(&pinned).expect("a test");
    assert!(test.contains("require(\"lib.text\").clean("), "{test}");
    assert!(!test.contains("abc"), "{test}");

    let file = probe.root.join("plugins").join(PLUGIN).join("lib/text.lua");
    let edited = HELPER.replace("trimmed:upper()", "trimmed:lower()");
    std::fs::write(&file, edited).expect("an edit");
    host::reload(PLUGIN);
    assert_eq!(code_of(&make(&pinned).expect("a call")), ["\"hello!\""]);
}

#[test]
fn a_local_function_of_the_main_file_is_reached_and_its_effects_are_told() {
    let mut probe = Probe::start("local", HELPER);
    let functions = pins::functions(MAIN);
    let doubled = functions
        .iter()
        .find(|function| function.name == "doubled")
        .expect("a function");

    let target = Target {
        chunk: PLUGIN.to_owned(),
        name: "doubled".to_owned(),
        which: 0,
    };

    let call = probe.pin(PLUGIN, doubled).expect("a pin");
    let pinned = pinned(target, call);
    let made = make(&pinned).expect("a call");

    assert_eq!(code_of(&made), ["8"]);
    assert_eq!(value_on(&made, 3, "twice").as_deref(), Some("8"));
    assert_eq!(made.calls.get("storage.set"), Some(&1));
    assert_eq!(made.reached_by, None);
    assert!(write_test(&pinned).is_err());
}

#[test]
fn a_call_with_a_function_among_its_values_cannot_be_pinned() {
    let mut probe = Probe::start("function", HELPER);
    let functions = pins::functions(HELPER);
    pins::wait_for(
        helper_target().chunk,
        functions[0].line,
        functions[0].parameters.clone(),
    );
    host::eval(
        PLUGIN,
        "require(\"lib.text\").clean(\"a\", { mark = \"!\", done = fn() end })",
    );
    probe.simulator.tick(NOW_MS + 50.0);
    let caught = pins::caught().expect("an answer");
    pins::stop_waiting();

    assert_eq!(
        caught.unwrap_err(),
        "options holds a function, which can't be pinned"
    );
}

#[test]
fn an_edit_that_does_not_compile_says_where_it_went_wrong() {
    let mut probe = Probe::start("broken", HELPER);
    let target = helper_target();
    let call = probe
        .pin(&target.chunk, &pins::functions(HELPER)[0])
        .expect("a pin");
    let file = probe.root.join("plugins").join(PLUGIN).join("lib/text.lua");
    std::fs::write(&file, format!("lower{HELPER}")).expect("an edit");
    host::reload(PLUGIN);
    let problem = make(&pinned(target, call)).expect_err("a problem");

    assert!(problem.contains("lib.text:1: syntax error"), "{problem}");
}
