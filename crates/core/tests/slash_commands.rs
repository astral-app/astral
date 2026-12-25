use astral_core::lua::host::http::{CommandContext, CommandReply, command_list, run_command};
use serde_json::{Value, json};

use super::support::{self, developer_settings, eval, start_host, stop_host, write};

const PLUGIN: &str = "astral.slash";
const CHANNEL: &str = "100000000000000002";

const COMMANDS: &str = r#"
seen = {}
local fn note(args, context)
	seen[#seen + 1] = (context.subcommand or "-") .. ":" .. tostring(args.text or args.count or args.style)
	return "done"
end
astral.commands.register({
	name = "stamp",
	description = "Stamp",
	options = {
		{ name = "style", type = "string", choices = { "short", { name = "Long", value = "long" } } },
		{ name = "count", type = "integer", min_value = 1, max_value = 5 },
		{ name = "text", type = "string", min_length = 2, max_length = 4 },
		{ name = "where", type = "channel", channel_types = { 0, 5 } },
		{ name = "who", type = "mentionable" },
		{ name = "file", type = "attachment" },
	},
	execute = note,
})
astral.commands.register({
	name = "note",
	description = "Notes",
	subcommands = {
		{ name = "add", description = "Add one", options = { { name = "text", type = "string" } }, execute = note },
		{ name = "list", subcommands = { { name = "all", execute = note } } },
	},
})
fn refused(spec)
	spec.description = "x"
	return select(2, pcall(astral.commands.register, spec))
end
"#;

fn option(kind: i64, name: &str, value: &Value) -> Value {
    json!({ "type": kind, "name": name, "value": value })
}

fn answer(name: &str, options: &Value) -> String {
    let context = CommandContext {
        channel_id: CHANNEL.to_owned(),
        guild_id: None,
    };

    match run_command(name, options, &context) {
        Some(CommandReply::Local(reply)) => reply["content"].as_str().unwrap_or("").to_owned(),
        _ => "nothing".to_owned(),
    }
}

fn listed(name: &str) -> Value {
    command_list()
        .as_array()
        .and_then(|commands| commands.iter().find(|command| command["name"] == name))
        .expect("the command")["options"]
        .clone()
}

#[test]
fn commands_take_choices_limits_and_subcommands() {
    let root = support::work("slash-commands");
    write(
        &root.join("plugins/slash/manifest.toml"),
        "id = 'astral.slash'\nname = 'Slash'\nversion = '1.0'\nmin_api_version = '0.26.0'\nmain = 'main.lua'\npermissions = ['commands']\n",
    );
    write(&root.join("plugins/slash/main.lua"), COMMANDS);
    start_host(&root, developer_settings(&root), None);

    let stamp = listed("stamp");
    assert_eq!(
        stamp[0]["choices"],
        json!([{ "name": "short", "value": "short" }, { "name": "Long", "value": "long" }])
    );
    assert_eq!(stamp[1]["max_value"], 5);
    assert_eq!(stamp[3]["channel_types"], json!([0, 5]));
    assert_eq!(
        (&stamp[4]["type"], &stamp[5]["type"]),
        (&json!(9), &json!(11))
    );
    let note = listed("note");
    assert_eq!((&note[0]["type"], &note[1]["type"]), (&json!(1), &json!(2)));
    assert_eq!(note[1]["options"][0]["name"], "all");

    assert_eq!(
        answer("stamp", &json!([option(3, "style", &json!("long"))])),
        "done"
    );

    for (kind, name, value) in [
        (3, "style", json!("wide")),
        (4, "count", json!(6)),
        (3, "text", json!("a")),
        (3, "text", json!("abcde")),
    ] {
        let reply = answer("stamp", &json!([option(kind, name, &value)]));
        assert!(reply.contains(name), "{reply}");
    }

    assert_eq!(
        answer(
            "note",
            &json!([{ "type": 1, "name": "add", "options": [option(3, "text", &json!("milk"))] }])
        ),
        "done"
    );
    assert_eq!(
        answer(
            "note",
            &json!([{ "type": 2, "name": "list", "options": [{ "type": 1, "name": "all" }] }])
        ),
        "done"
    );
    assert_eq!(answer("note", &json!([])), "nothing");
    assert_eq!(
        eval(PLUGIN, "return table.concat(seen, ' ')"),
        "-:long add:milk list all:nil"
    );

    for (spec, problem) in [
        ("{ name = 'a' }", "execute must be a function"),
        (
            "{ name = 'a', execute = fn() end, subcommands = { { name = 'b', execute = fn() end } } }",
            "no options or execute of its own",
        ),
        (
            "{ name = 'a', execute = fn() end, options = { { name = 'b', type = 'user', min_value = 1 } } }",
            "option 1 is a user and can't have min_value",
        ),
        (
            "{ name = 'a', execute = fn() end, options = { { name = 'b', type = 'integer', choices = { 'x' } } } }",
            "option 1 has a wrong choices",
        ),
        (
            "{ name = 'a', execute = fn() end, options = { { name = 'b', choices = { 'x' }, autocomplete = fn() end } } }",
            "either choices or autocomplete",
        ),
    ] {
        let refused = eval(PLUGIN, &format!("return refused({spec})"));
        assert!(refused.contains(problem), "{refused}");
    }

    stop_host();
}
