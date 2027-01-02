use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use astral_mirror::Unsent;

use astral_phone::{
    Frame, Input, Network, Object, ObjectChange, ObjectPlace, Pace, Setup, Simulator, Touch,
    write_scenario,
};

use astral_world::World;
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(5);
const ME: &str = "1300000000020000100";
const SOL: &str = "1300000000020000103";

const MANIFEST: &str = r#"schema = 1
id = "studio.probe"
name = "Probe"
version = "1.0.0"
description = "Exercises the simulated phone."
main = "main.lua"
permissions = ["discord.messages.send", "discord.api", "events.messages", "events.gateway", "discord.messages", "discord.messages.content", "ui.clipboard", "gateway", "events.lifecycle", "storage", "ui.toasts", "ui.dialogs", "commands", "ui.patch", "ui.insert", "ui.decorate", "ai", "gateway.send", "discord.voice", "ui.navigate", "net.discord", "messages.local", "ui.notifications", "background"]

[[authors]]
name = "adrian"
id = "224617799434108928"
"#;

struct Run {
    simulator: Simulator,
    root: PathBuf,
    frames: Vec<Frame>,
    effects: Vec<Value>,
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
        * 1000.0
}

fn visit<'a>(tree: &'a Value, found: &mut Vec<&'a Value>) {
    found.push(tree);

    for child in tree["children"].as_array().into_iter().flatten() {
        visit(child, found);
    }
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");

    for entry in std::fs::read_dir(from).expect("a plugin").flatten() {
        let target = to.join(entry.file_name());

        if entry.path().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("a file");
        }
    }
}

fn add_screen(simulator: &mut Simulator, name: &str) {
    let path = format!(
        "{}/../../apps/web/screens/{name}.bin",
        env!("CARGO_MANIFEST_DIR")
    );
    simulator
        .add_screen(name, &std::fs::read(path).expect("a capture"))
        .expect("a screen");
}

fn start(plugin: Option<&str>, scene: &str) -> Run {
    start_with(plugin, &[], scene)
}

fn start_with(plugin: Option<&str>, released: &[&str], scene: &str) -> Run {
    start_on(plugin, released, scene, None)
}

fn start_on(plugin: Option<&str>, released: &[&str], scene: &str, api: Option<&str>) -> Run {
    start_set(plugin, released, &json!({ "scene": scene, "api": api }))
}

fn start_set(plugin: Option<&str>, released: &[&str], choices: &Value) -> Run {
    let root = std::env::temp_dir().join(format!("astral-simulator-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("a folder");
    std::fs::write(
        root.join("settings.toml"),
        "[astral]\ndeveloper-mode = true\n",
    )
    .expect("settings");

    if let Some(source) = plugin {
        let folder = root.join("plugins/studio-probe");
        std::fs::create_dir_all(&folder).expect("a plugin folder");
        std::fs::write(folder.join("manifest.toml"), MANIFEST).expect("a manifest");
        std::fs::write(folder.join("main.lua"), source).expect("a plugin");
    }

    for name in released {
        copy_folder(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../packages/addons/plugins")
                .join(name),
            &root.join("plugins").join(name),
        );
    }

    let mut setup =
        json!({ "root": root.to_string_lossy(), "version": "9.0.0", "now_ms": now_ms() });
    setup
        .as_object_mut()
        .expect("a setup")
        .extend(choices.as_object().cloned().unwrap_or_default());
    let setup: Setup = serde_json::from_value(setup).expect("a setup");
    let mut simulator = Simulator::start(setup, |_| Value::Null).expect("a phone");

    add_screen(&mut simulator, "flow");
    simulator.boot();

    let mut run = Run {
        simulator,
        root,
        frames: Vec::new(),
        effects: Vec::new(),
    };

    run.tick();

    run
}

impl Run {
    fn tick(&mut self) {
        self.tick_at(now_ms());
    }

    fn settle_at(&mut self, now_ms: f64) {
        let mut quiet = 0;

        for _ in 0..500 {
            let drawn = self.frames.len();
            self.tick_at(now_ms);

            quiet = if self.frames.len() == drawn {
                quiet + 1
            } else {
                0
            };

            if quiet == 20 {
                return;
            }

            std::thread::sleep(Duration::from_millis(10));
        }

        panic!("the phone keeps drawing");
    }

    fn tick_at(&mut self, now_ms: f64) {
        let tick = self.simulator.tick(now_ms);
        self.frames.extend(tick.frames);
        let (loads, effects): (Vec<_>, Vec<_>) = tick
            .effects
            .into_iter()
            .partition(|effect| effect["kind"] == "load");
        self.effects.extend(effects);

        for load in &loads {
            add_screen(
                &mut self.simulator,
                load["name"].as_str().expect("a capture's name"),
            );
        }

        if !loads.is_empty() {
            self.tick();
        }
    }

    fn frame(&self) -> &Frame {
        self.frames.last().expect("a frame")
    }

    fn node(&self, wanted: impl Fn(&Value) -> bool) -> Option<i32> {
        let mut found = Vec::new();
        visit(&self.frame().tree, &mut found);

        found
            .into_iter()
            .rfind(|node| wanted(node))
            .and_then(|node| i32::try_from(node["id"].as_i64()?).ok())
    }

    fn named(&self, id: &str) -> i32 {
        self.node(|node| node["props"]["accessibilityId"] == id)
            .unwrap_or_else(|| panic!("no {id} on {}", self.frame().route))
    }

    fn tap(&mut self, id: &str) {
        let node = self.named(id);
        assert!(self.frame().taps.contains(&node), "{id} does not take taps");
        assert!(self.simulator.touch(&[node], Touch::Tap), "{id} is dead");
        self.tick();
    }

    fn starting(&self, prefix: &str) -> String {
        let tree = self.frame().tree.to_string();
        let start = tree.find(prefix).expect("a named node");
        tree[start..]
            .split('"')
            .next()
            .unwrap_or_default()
            .to_owned()
    }

    fn unsent(&self, content: &str) -> Option<Option<Unsent>> {
        self.simulator
            .client()
            .snapshot()
            .messages
            .remove(self.simulator.channel())?
            .into_iter()
            .find(|message| message.content == content)
            .map(|message| message.unsent)
    }

    fn shows(&self, text: &str) -> bool {
        self.frame().tree.to_string().contains(text)
    }

    fn wait(&mut self, what: &str, done: impl Fn(&Run) -> bool) {
        let deadline = Instant::now() + WAIT;

        while !done(self) {
            assert!(
                Instant::now() < deadline,
                "{what} never came: {:?}",
                self.effects
            );
            std::thread::sleep(Duration::from_millis(5));
            self.tick();
        }
    }

    fn write(&mut self, text: &str) {
        let node = self.named("composer");
        self.simulator.type_into(node, text);
        self.tick();
    }

    fn types(&self) -> bool {
        self.simulator
            .server()
            .typing
            .values()
            .any(|people| people.contains_key(ME))
    }

    fn row(&self, content: &str) -> (i32, String) {
        let mut found = Vec::new();
        visit(&self.frame().tree, &mut found);
        let row = found
            .into_iter()
            .rfind(|node| {
                node["props"]["accessibilityId"] == "message-row"
                    && node["props"]["accessibilityLabel"]
                        .as_str()
                        .is_some_and(|label| label.contains(content))
            })
            .expect("a message");

        (
            row["id"]
                .as_i64()
                .and_then(|id| i32::try_from(id).ok())
                .unwrap_or_default(),
            row["props"]["key"].as_str().unwrap_or_default().to_owned(),
        )
    }
}

#[test]
fn the_phone_opens_on_the_chat_above_the_channel_list() {
    let run = start(None, "usual");
    let routes: Vec<_> = run
        .frames
        .iter()
        .map(|frame| (frame.route, frame.depth))
        .collect();
    assert_eq!(routes, [("home", 0), ("chat", 1)]);
    assert!(run.shows("has anyone") || run.shows("Has anyone tried"));
}

const CLOCK_PROBE: &str = r#"
local january, july = 1768478400000, 1784116800000

astral.events.on("gateway", fn()
    print("clock", astral.time.parts(january).hour, astral.time.parts(july).hour,
        astral.time.iso(astral.time.now_ms(), { local_time = true }):sub(12, 16))
end, { "MESSAGE_CREATE" })
"#;

#[test]
fn an_addon_reads_the_clock_of_the_chosen_time_zone() {
    let mut run = start_set(
        Some(CLOCK_PROBE),
        &[],
        &json!({ "scene": "usual", "zone": {
            "name": "Europe/Berlin",
            "changes": [[0, 3600], [1_774_746_000_000_i64, 7200], [1_792_890_000_000_i64, 3600], [1_806_195_600_000_i64, 7200]],
        } }),
    );
    run.write("what time is it");
    run.tap("send");
    run.wait("the clock", |run| {
        run.effects
            .iter()
            .any(|effect| effect.to_string().contains("clock 13 14"))
    });
    let told = run
        .effects
        .iter()
        .find(|effect| effect.to_string().contains("clock 13 14"))
        .expect("a line")
        .to_string();
    let (row, _) = run.row("what time is it");
    let mut found = Vec::new();
    visit(&run.frame().tree, &mut found);
    let shown = found
        .into_iter()
        .find(|node| node["id"] == row)
        .expect("the message")
        .to_string();
    let clock = told
        .split(['"', ' '])
        .rfind(|text| text.len() == 5 && text.contains(':'))
        .expect("a time");
    let (hour, minute) = clock.split_once(':').expect("hours and minutes");
    let minutes = hour.parse::<u32>().unwrap() * 60 + minute.parse::<u32>().unwrap();
    let just_before = (minutes + 1439) % 1440;
    let times = [minutes, just_before].map(|at| format!("{:02}:{:02}", at / 60, at % 60));
    assert!(
        times.iter().any(|time| shown.contains(time)),
        "{clock} is not beside {shown}"
    );
}

#[test]
fn a_message_is_written_sent_answered_and_deleted() {
    let mut run = start(None, "usual");
    run.write("hello from the studio");
    assert!(run.types());
    assert!(run.shows("\"value\":\"hello from the studio\""));
    run.tap("send");
    assert!(!run.types());
    assert!(run.shows("\"value\":\"\""));
    let (row, message) = run.row("hello from the studio");
    run.simulator
        .act_as(&json!({ "kind": "react", "user": SOL, "message": message, "emoji": "🔥" }))
        .expect("a reaction");
    run.tick();
    let pill = run
        .node(|node| node["props"]["accessibilityLabel"] == "🔥, 1 reactions, press to react")
        .expect("the reaction");
    assert!(run.simulator.touch(&[pill], Touch::Tap));
    run.tick();
    assert!(run.shows("🔥, 2 reactions, press to unreact"));
    assert!(run.simulator.touch(&[row], Touch::Hold));
    run.tick();
    assert_eq!((run.frame().route, run.frame().depth), ("menu", 2));
    run.tap("message.actions.delete");
    assert_eq!(run.frame().route, "chat");
    assert!(!run.shows("hello from the studio"));
}

fn change(place: &ObjectPlace, field: &str, value: &Value) -> ObjectChange {
    serde_json::from_value(json!({
        "place": place, "field": field, "change": { "to": "value", "value": value },
    }))
    .expect("a change")
}

fn place_of(objects: &[Object], kind: &str) -> ObjectPlace {
    objects
        .iter()
        .map(|object| object.place.clone())
        .find(|place| json!(place.kind) == kind)
        .unwrap_or_else(|| panic!("a {kind}"))
}

#[test]
fn a_message_on_the_screen_opens_its_data_and_an_edit_is_drawn_and_undone() {
    let mut run = start(None, "usual");
    let (row, message) = run.row("the new build looks");
    let objects = run.simulator.objects_at(&[row]);
    let user = place_of(&objects, "user");
    assert_eq!(place_of(&objects, "message").id, message);

    let layer = run
        .node(|node| node["props"]["accessibilityId"].is_null())
        .expect("a layer without a name");
    let behind = run.simulator.objects_at(&[layer, row]);
    assert_eq!(place_of(&behind, "message").id, message);

    for kind in ["member", "channel", "guild"] {
        place_of(&objects, kind);
    }

    let name = objects
        .iter()
        .find(|object| object.place == user)
        .map(|object| object.title.clone())
        .expect("a name");
    let shown = run.simulator.nodes_showing(&user);
    let mut nodes = Vec::new();
    visit(&run.frame().tree, &mut nodes);
    let texts: Vec<String> = nodes
        .into_iter()
        .filter(|node| shown.iter().any(|id| node["id"] == *id))
        .map(|node| node["props"].to_string())
        .collect();
    assert!(texts.iter().any(|props| props.contains(&name)), "{texts:?}");
    assert!(shown.len() < 60, "{}", shown.len());
    assert_eq!(
        run.simulator
            .nodes_showing(&place_of(&objects, "message"))
            .into_iter()
            .collect::<Vec<_>>(),
        [row]
    );

    run.simulator
        .edit_object(&change(&user, "global_name", &json!("Someone new")))
        .expect("an edit");
    run.tick();
    assert!(run.shows("Someone new"));
    assert!(run.simulator.undo_object());
    run.tick();
    assert!(!run.shows("Someone new") && run.shows(&name));
    assert!(!run.simulator.undo_object());
}

#[test]
fn addons_hear_an_edit_of_the_data_as_a_gateway_event() {
    let source = r#"
astral.events.on("gateway", function(event)
    print("heard " .. tostring(event.data.user.global_name))
end, {"GUILD_MEMBER_UPDATE"})
"#;
    let mut run = start(Some(source), "usual");
    let (row, _) = run.row("the new build looks");
    let user = place_of(&run.simulator.objects_at(&[row]), "user");
    run.simulator
        .edit_object(&change(&user, "global_name", &json!("Renamed")))
        .expect("an edit");
    run.wait("the addon", |run| {
        run.effects.iter().any(|effect| {
            effect["line"]
                .as_str()
                .is_some_and(|line| line.contains("heard Renamed"))
        })
    });
}

#[test]
fn a_reply_names_who_it_answers() {
    let mut run = start(None, "usual");
    let (row, _) = run.row("the new build looks");
    assert!(run.simulator.touch(&[row], Touch::Hold));
    run.tick();
    run.tap("message.actions.reply");
    assert!(run.shows("composer.context.cancel"));
    run.write("agreed");
    run.tap("send");
    assert!(!run.shows("composer.context.cancel"));
    let server = run.simulator.server();
    let last = server.messages["1580000000000001002"]
        .values()
        .next_back()
        .expect("the reply");
    assert_eq!(last["referenced_message"]["author"]["username"], "marlow");
}

#[test]
fn channels_open_and_locked_ones_take_no_messages() {
    let mut run = start(None, "usual");
    assert!(run.simulator.back());
    run.tick();
    assert_eq!(run.frame().route, "home");
    run.tap("navigation.channel:1580000000000001001");
    assert_eq!(run.frame().route, "chat");
    assert!(run.shows("Welcome to the lounge."));
    assert!(
        run.node(|node| node["props"]["accessibilityId"] == "composer")
            .is_none()
    );
    run.simulator.back();
    run.tick();
    run.tap("navigation.category:1580000000000001000");
    assert!(!run.shows("navigation.channel:1580000000000001003"));
}

#[test]
fn addons_change_hear_and_send_messages() {
    let source = r#"
print("loaded", 2)
astral.messages.transform(function(content)
    return (content:gsub("colour", "color"))
end)
astral.events.on("gateway", function(event)
    local data = event.data or event.d
    if data.content == "ping" then
        astral.discord.request({ method = "POST", path = "/channels/" .. data.channel_id .. "/messages", body = { content = "pong" } }, function(response)
            astral.ui.copy("sent " .. tostring(response.status))
        end)
    end
end, { "MESSAGE_CREATE" })
"#;
    let mut run = start(Some(source), "usual");
    run.wait("the log", |run| {
        run.effects.iter().any(|effect| {
            effect["line"]
                .as_str()
                .is_some_and(|line| line.ends_with(": loaded 2"))
        })
    });
    run.write("colour cat");
    run.tap("send");
    run.wait("the changed message", |run| run.shows("color cat"));
    run.simulator
        .act_as(&json!({ "kind": "message", "user": SOL, "content": "ping" }))
        .expect("a message");
    run.wait("the answer", |run| {
        run.shows("\"pong\"") || run.shows("pong")
    });
    run.wait("the status", |run| {
        run.effects
            .contains(&json!({ "kind": "clipboard", "text": "sent 200" }))
    });
}

#[test]
fn one_hook_changes_sent_and_received_messages() {
    let source = r#"
astral.messages.hook({
    send = function(message)
        if message.content == "kept back" then return false end
        message.content = message.content:gsub("colour", "color")
        return message
    end,
    receive = function(message)
        if message.content == "out of sight" then return false end
        if message.content ~= "knock knock" then return nil end
        message.content = "who is there"
        return message
    end,
})
print("hooked")
"#;
    let mut run = start(Some(source), "usual");
    run.wait("the hook", |run| {
        run.effects.iter().any(|effect| {
            effect["line"]
                .as_str()
                .is_some_and(|line| line.ends_with(": hooked"))
        })
    });
    run.write("kept back");
    run.tap("send");
    run.write("colour cat");
    run.tap("send");
    run.wait("the changed message", |run| run.shows("color cat"));
    assert!(!run.shows("kept back"));

    for content in ["out of sight", "knock knock"] {
        run.simulator
            .act_as(&json!({ "kind": "message", "user": SOL, "content": content }))
            .expect("a message");
    }

    run.wait("the changed answer", |run| run.shows("who is there"));
    assert!(!run.shows("out of sight") && !run.shows("knock knock"));
}

#[test]
fn astrals_settings_open_inside_discords() {
    let mut run = start(None, "usual");
    run.simulator.back();
    run.tick();
    run.tap("you_bar_profile_button");
    run.tap("you_tab_settings_button");
    let depth = run.frame().depth;
    run.tap("settings.row.astral.plugins");
    run.wait("the page", |run| run.shows("astral.search.plugins"));
    assert_eq!(run.frame().depth, depth + 1);
    let tree = run.frame().tree.to_string();
    assert!(!tree.contains("settings.row.astral.plugins"));
    assert!(tree.contains("you_tab_settings_button"));
    assert!(run.simulator.back());
    run.wait("the settings", |run| run.frame().depth == depth);
    assert_eq!(run.frame().route, "settings");
}

#[test]
fn a_message_written_offline_fails_and_can_be_retried() {
    let mut run = start(None, "usual");
    run.simulator.set_network(Network::Offline);
    run.write("are we online");
    run.tap("send");
    assert!(!run.shows("\"value\":\"are we online\""));
    assert_eq!(run.unsent("are we online"), Some(Some(Unsent::Sending)));
    run.wait("the failure", |run| {
        run.unsent("are we online") == Some(Some(Unsent::Failed))
    });

    run.simulator.set_network(Network::Online);
    let (row, _) = run.row("are we online");
    assert!(run.simulator.touch(&[row], Touch::Hold));
    run.tick();
    assert!(!run.shows("message.actions.edit"));
    run.tap("message.actions.retry");
    run.wait("the message", |run| {
        run.unsent("are we online") == Some(None)
    });
    let sent = messages_in(
        run.simulator.server(),
        run.simulator.channel(),
        "are we online",
    );
    let shown = messages_in(
        run.simulator.client(),
        run.simulator.channel(),
        "are we online",
    );
    assert_eq!((sent, shown), (1, 1));
}

fn messages_in(world: &World, channel: &str, content: &str) -> usize {
    world.messages[channel]
        .values()
        .filter(|message| message["content"] == content)
        .count()
}

fn write_as_someone(run: &mut Run, content: &str) {
    let command = json!({ "user": SOL, "kind": "message", "content": content });
    run.simulator.act_as(&command).expect("it was sent");
}

#[test]
fn events_wait_while_the_phone_is_offline_and_come_back_in_order() {
    let source = "astral.events.on('gateway', function(event) print('saw ' .. event.type .. ' ' .. tostring(event.data and event.data.content)) end, {'MESSAGE_CREATE', 'RESUMED'})";
    let mut run = start(Some(source), "usual");
    run.simulator.set_network(Network::Offline);
    write_as_someone(&mut run, "first while away");
    write_as_someone(&mut run, "second while away");
    run.tick();
    assert!(!run.shows("while away"));

    run.simulator.set_network(Network::Online);
    run.tick();
    assert!(run.shows("second while away"));
    let logs = ask(&mut run, "GET", "/logs", &Value::Null).to_string();
    let places: Vec<Option<usize>> = ["first while away", "second while away", "saw RESUMED"]
        .iter()
        .map(|line| logs.find(line))
        .collect();
    assert!(
        places.iter().all(Option::is_some) && places.is_sorted(),
        "{logs}"
    );
}

#[test]
fn a_slow_connection_brings_messages_late_and_a_fast_one_at_once() {
    let mut run = start(None, "usual");
    write_as_someone(&mut run, "at once");
    let channel = run.simulator.channel().to_owned();
    assert_eq!(messages_in(run.simulator.client(), &channel, "at once"), 1);

    run.simulator.set_network(Network::Edge);
    write_as_someone(&mut run, "a bit later");
    assert_eq!(
        messages_in(run.simulator.client(), &channel, "a bit later"),
        0
    );
    run.wait("the late message", |run| {
        messages_in(run.simulator.client(), &channel, "a bit later") == 1
    });
}

#[test]
fn a_phone_started_offline_meets_discord_once_it_is_online() {
    let source = "astral.events.on('gateway', function(event) print('saw ' .. event.type) end, {'READY', 'RESUMED'})";
    let choices = json!({ "scene": "usual", "network": "offline" });
    let mut run = start_set(Some(source), &[], &choices);
    run.tick();
    let before = ask(&mut run, "GET", "/logs", &Value::Null).to_string();
    assert!(!before.contains("saw READY"), "{before}");

    run.simulator.set_network(Network::Lte);
    let deadline = Instant::now() + WAIT;
    let mut after = String::new();

    while !after.contains("saw READY") {
        assert!(Instant::now() < deadline, "no session came: {after}");
        run.tick();
        after = ask(&mut run, "GET", "/logs", &Value::Null).to_string();
    }

    assert!(!after.contains("saw RESUMED"), "{after}");
}

fn sent_by_helper(run: &Run) -> String {
    run.simulator.client().messages[run.simulator.channel()]
        .values()
        .rfind(|message| message["author"]["username"] == "helper")
        .and_then(|message| message["id"].as_str())
        .expect("an answer")
        .to_owned()
}

#[test]
fn a_bots_buttons_menu_and_form_work_on_the_screen() {
    let mut run = start(None, "usual");
    run.write("/panel");
    run.tap("send");
    run.wait("the panel", |run| run.shows("Press something."));
    let panel = sent_by_helper(&run);
    assert!(run.shows("/panel"));

    run.tap(&format!("message.component:{panel}:change"));
    assert!(run.shows("You changed this message."));

    run.tap(&format!("message.component:{panel}:color"));
    let finger = [run.named("launch-pad-frame"), run.named("pink")];
    assert!(run.simulator.touch(&finger, Touch::Tap));
    run.tick();
    run.wait("the choice", |run| run.shows("You picked pink."));

    run.tap(&format!("message.component:{panel}:open-form"));
    run.wait("the form", |run| run.shows("bot.form:title"));
    let title = run.named("bot.form:title");
    run.simulator.type_into(title, "Icons");
    run.tick();
    run.tap("bot.form.submit");
    run.wait("the thanks", |run| run.shows("Only you can see this"));
    assert!(run.shows("Thank you for"));

    let whisper = sent_by_helper(&run);
    run.tap(&format!("message.dismiss:{whisper}"));
    assert!(!run.shows("Thank you for"));
}

const LUNCH: &str = r#"
astral.commands.register({ name = "lunch", description = "Asks", execute = || -> {
	content = "Hungry?",
	components = { { type = 1, components = { { type = 2, style = 1, label = "Order", custom_id = "order:soup" } } } },
} })
astral.messages.on_control("order", |used| -> { form = { id = "note", title = "Your order", components = {
	{ type = 18, label = "Name", component = { type = 4, style = 1, custom_id = "name" } },
} } })
astral.messages.on_control("note", |used| -> "Soup for " .. used.fields.name)
"#;

#[test]
fn an_addons_own_buttons_and_form_work_on_the_screen() {
    let mut run = start(Some(LUNCH), "usual");
    run.write("/lunch");
    run.tap("send");
    run.wait("the question", |run| run.shows("Hungry?"));
    let button = run.starting("message.component:");
    run.tap(&button);
    run.wait("the form", |run| run.shows("bot.form:name"));
    let name = run.named("bot.form:name");
    run.simulator.type_into(name, "Ada");
    run.tick();
    run.tap("bot.form.submit");
    run.wait("the answer", |run| run.shows("Soup for Ada"));
}

fn notifications(run: &mut Run) -> Vec<Value> {
    run.tick();
    run.tick();
    std::mem::take(&mut run.effects)
        .into_iter()
        .filter(|effect| {
            effect["kind"] == "notification" || effect["kind"] == "dismissNotifications"
        })
        .collect()
}

#[test]
fn a_mention_notifies_only_while_discord_is_away() {
    let source = "astral.events.on('notification.push', fn(push) if push.body:find('secret', 1, true) then return { title = push.title, body = 'hidden' } end end)";
    let mut run = start(Some(source), "usual");
    let me = run.simulator.server().me.clone();
    let call = format!("<@{me}> **look** here");
    write_as_someone(&mut run, &call);
    assert!(
        notifications(&mut run)
            .iter()
            .all(|shown| shown["kind"] == "dismissNotifications")
    );

    run.simulator.announce("app.background");
    write_as_someone(&mut run, "nothing for you");
    write_as_someone(&mut run, &call);
    write_as_someone(&mut run, &format!("<@{me}> secret"));
    let shown = notifications(&mut run);
    let channel = run.simulator.channel().to_owned();
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert_eq!(shown[0]["title"], "Sol (#chat, Studio Lounge)");
    assert_eq!(shown[0]["payload"]["group"], channel.as_str());
    assert!(
        shown[0]["payload"]["body"]
            .as_str()
            .is_some_and(|body| body.starts_with('@') && body.ends_with(" look here"))
    );
    assert_eq!(shown[1]["payload"]["body"], "hidden");

    let link = shown[0]["payload"]["link"].as_str().expect("a link");
    run.simulator.announce("app.foreground");
    assert!(run.simulator.visit(link));
    run.tick();
    run.tick();
    let kinds: Vec<&Value> = run.effects.iter().map(|effect| &effect["kind"]).collect();
    assert!(kinds.iter().any(|kind| **kind == "reveal"));
    assert!(kinds.iter().any(|kind| **kind == "dismissNotifications"));
}

fn sets_audio_speed(android: bool) -> bool {
    let run = start_set(
        None,
        &["voice-message-tools"],
        &json!({ "scene": "usual", "device": { "android": android } }),
    );

    run.effects
        .iter()
        .any(|effect| effect["kind"] == "audioRate")
}

#[test]
fn only_an_iphone_lets_an_addon_change_the_speed_of_voice_messages() {
    assert!(sets_audio_speed(false));
}

#[test]
fn an_android_phone_keeps_the_speed_of_voice_messages() {
    assert!(!sets_audio_speed(true));
}

#[test]
fn an_addon_keeps_working_in_the_background_of_an_iphone() {
    let source = "astral.background.continue('Upload', fn(kind) print('kept ' .. kind) end)";
    let mut run = start(Some(source), "usual");
    run.wait("the work", |run| {
        run.effects
            .iter()
            .any(|effect| effect.to_string().contains("kept continued"))
    });
}

const CHAT: &str = "1580000000000001002";
const POSTS: usize = 40;

fn sent_until_confirmed(network: &str, body: &str) -> (usize, usize) {
    let source = format!(
        r#"
local function post(number)
    astral.discord.request({{
        method = "POST",
        path = "/channels/{CHAT}/messages",
        body = {{ content = "attempt " .. number, {body} }},
    }}, function(response)
        if not response.ok then post(number) end
    end)
end

for number = 1, {POSTS} do post(number) end
"#
    );
    let mut run = start_set(
        Some(&source),
        &[],
        &json!({ "scene": "usual", "network": network }),
    );
    run.simulator.lift_rate_limits();
    let begun = now_ms();

    for step in 0..100 {
        run.tick_at(begun + f64::from(step) * 1000.0);
        std::thread::sleep(Duration::from_millis(5));
    }

    let messages = run.simulator.server().snapshot().messages;
    let arrived = messages
        .values()
        .flatten()
        .filter(|message| message.content.starts_with("attempt "))
        .count();
    let unanswered = run
        .simulator
        .phone()
        .bridge()
        .calls_after(0)
        .iter()
        .filter(|call| {
            call["detail"]
                .as_str()
                .is_some_and(|detail| detail.starts_with("POST"))
                && call["reply"]
                    .as_str()
                    .is_some_and(|reply| reply.contains("answered 200, but"))
        })
        .count();

    (arrived, unanswered)
}

#[test]
fn repeating_a_request_whose_answer_was_lost_sends_it_twice() {
    let (arrived, unanswered) = sent_until_confirmed("unsteady", "");

    assert!(unanswered > 0);
    assert_eq!(arrived, POSTS + unanswered);
}

#[test]
fn repeating_a_request_that_never_arrived_sends_it_once() {
    assert_eq!(sent_until_confirmed("lossy", ""), (POSTS, 0));
}

#[test]
fn discord_sends_a_repeated_nonce_once() {
    let (arrived, unanswered) =
        sent_until_confirmed("unsteady", "nonce = tostring(number), enforce_nonce = true");

    assert!(unanswered > 0);
    assert_eq!(arrived, POSTS);
}

fn notifications_of_a_mention(push: bool) -> Vec<String> {
    let mut run = start_set(
        None,
        &["local-notifications"],
        &json!({ "scene": "usual", "device": { "push": push } }),
    );
    let me = run.simulator.server().me.clone();
    run.simulator.announce("app.background");
    run.tick();
    write_as_someone(&mut run, &format!("<@{me}> are you there"));
    run.settle_at(now_ms());

    notifications(&mut run)
        .into_iter()
        .filter(|effect| effect["kind"] == "notification")
        .map(|effect| effect["title"].as_str().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn a_phone_with_push_is_notified_by_discord_alone() {
    assert_eq!(
        notifications_of_a_mention(true),
        ["Sol (#chat, Studio Lounge)"]
    );
}

#[test]
fn a_phone_without_push_is_notified_by_an_addon_alone() {
    let shown = notifications_of_a_mention(false);

    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(!shown[0].contains('#'), "{shown:?}");
}

#[test]
fn a_message_built_from_parts_is_drawn_and_several_choices_are_sent_together() {
    let mut run = start(None, "usual");
    run.write("/layout");
    run.tap("send");
    run.wait("the parts", |run| {
        run.shows("What people shared this week.")
    });
    assert!(run.shows("studio-notes.txt"));
    let built = sent_by_helper(&run);
    run.tap(&format!("message.media:{built}:1"));
    assert_eq!(run.frame().route, "viewer");
    assert!(run.shows("viewer-content-2"));
    run.tap("viewer-close");
    run.tap(&format!("message.component:{built}:useful"));
    run.wait("the thanks", |run| run.shows("Only you can see this"));

    run.write("/pick");
    run.tap("send");
    run.wait("the menus", |run| run.shows("Pick a person or a role"));
    let menus = sent_by_helper(&run);
    run.tap(&format!("message.component:{menus}:toppings"));

    for option in ["cheese", "pineapple", "bot.form.submit"] {
        let finger = [run.named("launch-pad-frame"), run.named(option)];
        assert!(run.simulator.touch(&finger, Touch::Tap), "{option}");
        run.tick();
    }

    run.wait("the choice", |run| {
        run.shows("You picked cheese, pineapple.")
    });
}

#[test]
fn a_poll_is_voted_in_on_the_screen() {
    let mut run = start(None, "usual");
    let channel = run.simulator.channel().to_owned();
    let poll = json!({
        "question": { "text": "Tea?" },
        "answers": [{ "poll_media": { "text": "Green" } }, { "poll_media": { "text": "Black" } }],
        "duration": 24,
    });
    let sent = run
        .simulator
        .discord_request(
            "POST",
            &format!("/channels/{channel}/messages"),
            &json!({ "content": "", "poll": poll }),
        )
        .expect("an answer");
    let sent: Value = serde_json::from_slice(&sent.body).expect("a message");
    let id = sent["id"].as_str().expect("an id").to_owned();
    run.wait("the poll", |run| run.shows("Select one answer"));
    assert!(run.shows("23h left") || run.shows("1d left"));

    run.tap(&format!("poll-answer:{id}:1"));
    run.tap(&format!("poll-answer:{id}:2"));
    run.tap(&format!("poll-vote-{id}"));
    run.wait("the vote", |run| run.shows("Remove Vote"));
    assert!(run.shows("100%"));

    run.tap(&format!("poll-remove:{id}"));
    run.wait("no vote", |run| run.shows("Show results"));
    run.tap(&format!("poll-show-results:{id}"));
    assert!(run.shows("0%"));
}

#[test]
fn a_slow_bot_is_shown_thinking() {
    let mut run = start(None, "usual");
    run.write("/ping");
    run.tap("send");
    run.wait("the answer", |run| run.shows("Pong!"));
    run.write("/slow");
    run.tap("send");
    run.wait("the thinking", |run| run.shows("Helper is thinking"));
    run.wait("the answer", |run| run.shows("That took a moment"));
    assert!(!run.shows("Helper is thinking"));
    let tree = run.frame().tree.to_string();
    assert_eq!(tree.matches("\"text\":\"Helper\"").count(), 2);
}

#[test]
fn a_shared_video_shows_its_first_picture() {
    let mut run = start(None, "usual");
    run.simulator
        .act_as(&json!({ "kind": "share", "user": SOL, "part": "video" }))
        .expect("it was sent");
    run.tick();
    assert!(run.shows("studio-clip.mp4?format=webp"));
}

fn share(run: &mut Run, part: &str) {
    run.simulator
        .act_as(&json!({ "kind": "share", "user": SOL, "part": part }))
        .expect("it was sent");
    run.tick();
}

#[test]
fn a_picture_marked_as_a_spoiler_is_blurred_until_it_is_tapped() {
    let mut run = start(None, "usual");
    share(&mut run, "spoiler");
    assert!(run.shows("contentBlur"));
    let cover = run.starting("media.spoiler:");
    run.tap(&cover);
    assert!(!run.shows("contentBlur"));
    assert!(!run.shows("media.spoiler:"));
}

#[test]
fn a_picture_opens_full_screen_and_turns_to_the_others() {
    let mut run = start(None, "usual");
    share(&mut run, "picture");
    let depth = run.frame().depth;
    let picture = run.starting("message.media:");
    run.tap(&picture);
    assert_eq!(
        (run.frame().route, run.frame().depth),
        ("viewer", depth + 1)
    );
    assert_eq!(find_props(&run, "viewer-content-0", "key"), json!(picture));

    run.tap("viewer-content-tap");
    assert!(!run.shows("viewer-header"));
    run.tap("viewer-content-tap");
    run.tap("viewer-close");
    assert_eq!((run.frame().route, run.frame().depth), ("chat", depth));

    share(&mut run, "video");
    pressed_by(&mut run, "accessibilityLabel", "Video");
    assert_eq!(find_props(&run, "viewer-pages", "paging"), json!(true));
    run.tap("viewer-mute");
    assert!(run.shows("\"Unmute\""));
    run.tap("viewer-content-tap");
    assert!(run.shows("viewer-play"));
}

#[test]
fn an_avatar_opens_full_screen_from_its_profile() {
    let mut run = start(None, "usual");
    let avatar = run.starting("message.author:");
    run.tap(&avatar);
    assert_eq!(run.frame().route, "profile");
    run.tap("Avatar");
    assert_eq!(run.frame().route, "viewer");
    assert_eq!(find_props(&run, "viewer-content-0", "key"), json!("Avatar"));
    assert!(!run.shows("viewer-more"));
}

fn voice_effects(run: &Run) -> Vec<&Value> {
    run.effects
        .iter()
        .filter(|effect| effect["kind"] == "voice")
        .collect()
}

#[test]
fn a_voice_message_plays_pauses_and_changes_speed() {
    let mut run = start(None, "usual");
    share(&mut run, "voice");
    assert!(run.shows("\"text\":\"0:03\""));
    run.tap("voice-message-play");
    assert!(run.shows("Pause"));
    run.wait("a second of it", |run| run.shows("\"text\":\"0:01\""));
    run.tap("voice-speed");
    assert!(run.shows("1.5X"));
    run.tap("voice-message-play");
    assert!(run.shows("\"accessibilityLabel\":\"Voice Message\""));
    let told: Vec<&Value> = voice_effects(&run);
    assert_eq!(told[0]["at"], json!(0.0));
    assert_eq!(told[1]["speed"], json!(1.5));
    assert_eq!(told[2]["url"], Value::Null);
}

#[test]
fn a_playing_voice_message_is_drawn_only_when_its_wave_moves_on() {
    let mut run = start(None, "usual");
    share(&mut run, "voice");
    run.tap("voice-message-play");
    let now = now_ms();
    run.settle_at(now);

    let quiet_windows = (0..5).filter(|_| {
        let drawn = run.frames.len();

        for _ in 0..10 {
            run.tick_at(now + 1.0);
        }

        run.frames.len() <= drawn + 1
    });

    assert!(quiet_windows.count() >= 3);
}

#[test]
fn a_voice_message_ends_by_itself_and_stops_with_its_channel() {
    let mut run = start(None, "usual");
    share(&mut run, "voice");
    run.tap("voice-message-play");
    run.wait("the end", |run| !run.shows("Pause"));
    run.tap("voice-message-play");
    run.simulator.back();
    run.tick();
    run.tap("navigation.channel:1580000000000001003");
    assert_eq!(
        voice_effects(&run).last().expect("a stop")["url"],
        Value::Null
    );
}

#[test]
fn messages_that_arrived_elsewhere_start_below_a_red_line() {
    const LOUNGE: &str = "navigation.channel:1580000000000001001";
    const CHAT: &str = "navigation.channel:1580000000000001002";
    let mut run = start(None, "usual");
    write_as_someone(&mut run, "read at once");
    run.tick();
    run.tick();
    assert!(!run.shows("new-messages"));
    assert!(run.simulator.back());
    run.tick();
    run.tap(LOUNGE);
    run.simulator
        .act_as(&json!({
            "user": SOL, "kind": "message", "channel": "1580000000000001002",
            "content": format!("<@{ME}> over here"),
        }))
        .expect("it was sent");
    run.tick();
    assert!(run.simulator.back());
    run.tick();
    assert!(run.shows("1 mention"));
    run.tap(CHAT);
    run.tick();
    assert!(run.shows("new-messages"));
    assert!(run.simulator.back());
    run.tick();
    assert!(!run.shows("1 mention"));
}

#[test]
fn a_chat_scrolled_away_offers_the_way_back() {
    let mut run = start(None, "usual");
    assert!(!run.shows("Jump To Present"));
    run.simulator.happen(Input::Scrolled {
        away: true,
        past_new: false,
        top: None,
        bottom: None,
    });
    run.tick();
    let jump = run
        .node(|node| node["props"]["accessibilityLabel"] == "Jump To Present")
        .expect("a button");
    assert!(run.simulator.touch(&[jump], Touch::Tap));
    run.tick();
    assert!(run.effects.iter().any(|effect| effect["kind"] == "reveal"));
}

#[test]
fn an_addon_hears_which_messages_are_in_view() {
    let source = "astral.events.on('messages.visible', function(seen) print('sees ' .. #seen.messages .. ' ' .. seen.messages[1] .. ' ' .. tostring(seen.at_end)) end)";
    let mut run = start_on(Some(source), &[], "usual", Some("0.39.0"));
    run.tick();
    let channel = run.simulator.channel().to_owned();
    let ids: Vec<String> = run.simulator.client().messages[&channel]
        .values()
        .filter_map(|message| Some(message["id"].as_str()?.to_owned()))
        .collect();
    run.simulator.happen(Input::Scrolled {
        away: true,
        past_new: false,
        top: Some(ids[1].clone()),
        bottom: Some(ids[3].clone()),
    });
    let told = format!("sees 3 {} false", ids[1]);
    run.tick();
    let deadline = Instant::now() + WAIT;

    while !ask(&mut run, "GET", "/logs", &Value::Null)
        .to_string()
        .contains(&told)
    {
        assert!(Instant::now() < deadline, "the addon never heard: {told}");
        run.tick();
    }
}

#[test]
fn a_moderator_may_delete_what_others_wrote() {
    let mut run = start(None, "moderator");
    let (row, _) = run.row("the new build looks");
    assert!(run.simulator.touch(&[row], Touch::Hold));
    run.tick();
    run.tap("message.actions.delete");
    assert!(!run.shows("the new build looks"));
}

#[test]
fn a_slider_keeps_its_grip_while_its_row_is_redrawn() {
    let source = r#"
astral.settings.section("General"):number("delay", "Delay", { min = 0, max = 10, default = 2 })
"#;
    let mut run = start(Some(source), "usual");
    run.simulator.back();
    run.tick();
    run.tap("you_bar_profile_button");
    run.tap("you_tab_settings_button");
    run.tap("settings.row.astral.plugins");
    run.wait("the plugins", |run| {
        run.shows("astral.row.settings.plugin.")
    });
    let gear = run.starting("astral.row.settings.plugin.");
    run.tap(&gear);
    run.wait("the slider", |run| run.shows("astral.slider.10."));
    let slider = run.starting("astral.slider.10.");
    let node = run.named(&slider);

    for value in [3.0, 5.0, 8.0] {
        assert!(run.simulator.slide(node, value));
        run.tick();
    }

    let shown = run.named(&slider);
    run.wait("the value", |run| {
        run.frame().tree.to_string().contains("\"text\":\"8\"")
    });
    assert_ne!(shown, node);
}

fn ask(run: &mut Run, method: &str, route: &str, body: &Value) -> Value {
    let reply = run
        .simulator
        .dev(&json!({ "method": method, "route": route, "body": body.to_string() }));
    assert_eq!(reply["status"], 200, "{route}: {}", reply["body"]);

    reply["body"].clone()
}

fn index_of(id: &Value) -> usize {
    usize::try_from(id.as_u64().expect("an index")).expect("a usize")
}

const BUSY: &str = r#"
astral.storage.set("count", 1)

local fn add(left, right)
	local total = left + right
	return total
end

astral.time.every(60000, fn()
	print("sum " .. add(2, 3))
end)

astral.events.on("gateway", fn(event)
	return false
end, { astral.DispatchType.TypingStart })

astral.ui.toast("Hello", "there")
"#;

#[test]
fn an_addons_runs_calls_and_lines_are_recorded() {
    let mut run = start(None, "");
    ask(&mut run, "POST", "/activity", &json!({ "record": true }));
    ask(
        &mut run,
        "POST",
        "/debug",
        &json!({ "command": "record", "chunk": "studio.probe" }),
    );
    let pushed = ask(
        &mut run,
        "PUT",
        "/plugin",
        &json!({ "manifest": MANIFEST, "main": BUSY }),
    );
    assert_eq!(pushed["running"], true, "{pushed}");
    run.simulator.gateway(json!({
        "op": 0, "s": 5, "t": "TYPING_START",
        "d": { "user_id": SOL, "channel_id": "1300000000000000201" },
    }));
    run.tick();
    let before = ask(&mut run, "POST", "/activity", &json!({}));
    let timer = before["timers"][0].clone();
    assert_eq!(timer["interval"], 60_000);
    assert_eq!(before["events"][0]["types"], json!(["TYPING_START"]));

    let after = ask(
        &mut run,
        "POST",
        "/activity",
        &json!({ "fire": timer["id"] }),
    );
    let entries = after["entries"].as_array().expect("entries");

    let find = |kind: &str, key: &str, value: &str| {
        entries
            .iter()
            .find(|entry| entry["kind"] == kind && entry[key] == value)
            .unwrap_or_else(|| panic!("no {kind} {value} in {entries:#?}"))
    };

    let started = find("run", "stage", "start");
    assert_eq!(started["times"], 1, "a push starts an addon once");
    assert_eq!(
        entries
            .iter()
            .filter(|entry| entry["stage"] == "start")
            .count(),
        1
    );
    let toast = find("call", "path", "ui.toast");
    assert_eq!(toast["run"], started["id"]);
    assert_eq!(toast["arguments"], json!(["Hello", "there"]));
    assert_eq!(
        find("call", "path", "time.every")["arguments"][1],
        "<function>"
    );
    let dispatch = find("gateway", "type", "TYPING_START");
    assert_eq!(dispatch["outcome"], "dropped");
    assert_eq!(dispatch["run"], find("run", "stage", "gateway")["id"]);
    assert_eq!(
        find("log", "text", "sum 5")["run"],
        find("run", "stage", "timer")["id"]
    );

    let same = ask(
        &mut run,
        "POST",
        "/activity",
        &json!({ "seen": after["revision"] }),
    );
    assert!(same["entries"].is_null());

    let recorded = ask(
        &mut run,
        "POST",
        "/debug",
        &json!({ "command": "stopRecording" }),
    );
    let text = |id: &Value| recorded["texts"][index_of(id)].clone();
    let steps = recorded["steps"].as_array().expect("steps");
    let inside = steps
        .iter()
        .find(|step| step[0] == 6)
        .expect("the line inside add");
    let frames = &recorded["frames"][index_of(&inside[3])];
    assert_eq!(text(&frames[0][0]), "add");
    let locals: Vec<(Value, Value)> = recorded["locals"][index_of(&inside[4])]
        .as_array()
        .expect("locals")
        .iter()
        .map(|local| (text(&local[0]), text(&local[1])))
        .collect();
    assert_eq!(
        locals,
        [
            (json!("left"), json!("2")),
            (json!("right"), json!("3")),
            (json!("total"), json!("5")),
        ]
    );
    assert_eq!(recorded["runs"][index_of(&inside[1])], "timer");
    assert_eq!(
        recorded["storage"][index_of(&inside[2]) - 1],
        json!([{ "from": "storage", "key": "count", "value": "1" }])
    );
    ask(&mut run, "POST", "/activity", &json!({ "record": false }));
}

const LONG_LOOP: &str = r#"
local total = 0
for index = 1, 30000 do
	total += index % 3
end
"#;

#[test]
fn a_recording_keeps_long_runs_and_shares_repeated_state() {
    let mut run = start(None, "");
    ask(
        &mut run,
        "POST",
        "/debug",
        &json!({ "command": "record", "chunk": "studio.probe" }),
    );
    let started = Instant::now();
    let pushed = ask(
        &mut run,
        "PUT",
        "/plugin",
        &json!({ "manifest": MANIFEST, "main": LONG_LOOP }),
    );
    assert_eq!(pushed["running"], true, "{pushed}");
    let recorded = ask(
        &mut run,
        "POST",
        "/debug",
        &json!({ "command": "stopRecording" }),
    );
    let elapsed = started.elapsed();

    let steps = recorded["steps"].as_array().expect("steps");
    assert!(steps.len() > 60_000, "{} steps", steps.len());
    assert_eq!(recorded["full"], false);
    let frames = recorded["frames"].as_array().expect("frames").len();
    assert!(frames < 16, "{frames} distinct stacks");
    assert!(recorded["texts"].as_array().expect("texts").len() < steps.len());
    assert!(
        elapsed < Duration::from_secs(20),
        "recording took {elapsed:?}"
    );
}

const EARLY_SHEET: &str = r#"
astral.ui.sheet({ title = "Early", items = {
	{ type = astral.SheetItemType.Text, text = "Opened while starting" },
} }, fn(event) end)
"#;

#[test]
fn a_sheet_opened_while_starting_shows_once_discord_is_up() {
    let mut run = start(Some(EARLY_SHEET), "");

    for _ in 0..20 {
        run.tick();
        std::thread::sleep(Duration::from_millis(10));
    }

    assert!(
        run.effects
            .iter()
            .all(|effect| effect["kind"] != "unsupported"),
        "{:?}",
        run.effects
    );
    assert!(
        run.node(|node| node["props"]["text"] == "Opened while starting")
            .is_some()
    );
}

#[test]
fn released_plugins_hear_the_simulated_discord() {
    let mut run = start_with(
        None,
        &["message-logger", "silent-typing", "relationship-notifier"],
        "usual",
    );
    run.write("thinking");
    assert!(!run.types());

    let sent = run
        .simulator
        .act_as(&json!({ "kind": "message", "user": SOL, "content": "a secret" }))
        .expect("a message");
    run.tick();
    run.simulator
        .act_as(&json!({ "kind": "delete", "user": SOL, "message": sent["id"] }))
        .expect("a deletion");
    run.tick();
    assert!(run.shows("a secret"));

    for tie in ["friend", "none"] {
        run.simulator
            .act_as(&json!({ "kind": "tie", "user": SOL, "tie": tie }))
            .expect("a change");
    }

    run.wait("the notice", |run| run.shows("removed you"));
}

#[test]
fn settings_open_their_pages_and_keep_what_is_changed() {
    let mut run = start(None, "usual");
    run.simulator.visit("settings");
    run.tick();
    let depth = run.frame().depth;

    for (row, shown) in [
        ("settings.row.social", "Direct Message spam"),
        ("settings.row.privacy", "Use data to improve Discord"),
        ("settings.row.appearance", "DM List Message Previews"),
        ("settings.row.accessibility", "Official Messages"),
        ("settings.row.notifications", "Reaction Notifications"),
        ("Voice & Video", "Input Sensitivity"),
        ("Language", "Lietuviškai"),
        ("Chat", "Camera Uploads"),
        ("Advanced", "LaunchPad"),
    ] {
        run.tap(row);
        assert!(run.shows(shown), "{row} does not show {shown}");
        assert_eq!(run.frame().depth, depth + 1);
        assert!(run.simulator.back());
        run.tick();
        assert_eq!(run.frame().route, "settings");
    }

    run.tap("settings.row.social");
    let checked = |run: &Run, id: &str| Some(find_props(run, id, "accessibilityChecked"));
    let share = "settings.content_social.share_activity";
    assert_eq!(checked(&run, share), Some(json!(false)));
    run.tap(share);
    assert_eq!(checked(&run, share), Some(json!(true)));
    run.tap("social-spam-2");
    assert_eq!(checked(&run, "social-spam-0"), Some(json!(false)));
    assert_eq!(checked(&run, "social-spam-2"), Some(json!(true)));

    run.tap("social-tabs:segment:1");
    assert_eq!(find_props(&run, "social-pager", "page")["index"], json!(1));
    assert_eq!(run.frame().depth, depth + 1);
    run.tap("social-tabs:segment:0");
    assert_eq!(checked(&run, share), Some(json!(true)));

    let pager = run
        .node(|node| node["props"]["accessibilityId"] == "social-pager")
        .expect("the pages");
    run.simulator.happen(Input::Page {
        node: pager,
        page: 1,
    });
    run.tick();
    assert_eq!(find_props(&run, "social-pager", "page")["index"], json!(1));
    assert_eq!(run.frame().depth, depth + 1);
}

fn find_props(run: &Run, id: &str, name: &str) -> Value {
    let mut found = Vec::new();
    visit(&run.frame().tree, &mut found);
    found
        .into_iter()
        .rfind(|node| node["props"]["accessibilityId"] == id)
        .map(|node| node["props"][name].clone())
        .unwrap_or_default()
}

#[test]
fn the_composer_suggests_emoji_and_people() {
    let mut run = start(None, "usual");
    run.write("so happy :smil");
    assert!(run.shows("Emoji matching "));
    run.tap("composer.suggestion.emoji:1f604");
    assert!(run.shows("\"value\":\"so happy 😄 \""));
    assert!(!run.shows("Emoji matching "));
    run.write("ask @mar");
    let row = run.starting("composer.suggestion.user:");
    run.tap(&row);
    assert!(run.shows("\"value\":\"ask @marlow \""));
    run.tap("send");
    let server = run.simulator.server();
    let last = server.messages["1580000000000001002"]
        .values()
        .next_back()
        .expect("the message");
    let person = row.trim_start_matches("composer.suggestion.user:");
    assert_eq!(last["content"], format!("ask <@{person}>"));
}

#[test]
fn addon_commands_are_listed_run_and_answered() {
    let mut run = start(
        Some(
            "astral.commands.register({name = 'echo', description = 'Says it back', options = {{name = 'text', description = 'What', type = 'string', required = true}}, execute = function(args) return 'you said ' .. args.text end})",
        ),
        "usual",
    );
    run.write("/");
    run.wait("the command", |run| run.shows("/ echo"));
    assert!(run.shows("Says it back") && run.shows("/ shrug"));
    run.write("/ec");
    assert!(!run.shows("/ shrug"));
    let row = run.starting("composer.suggestion.command:");
    run.tap(&row);
    assert!(run.shows("\"value\":\"/echo \""));
    run.tap("send");
    assert!(run.effects.iter().any(|effect| {
        effect["name"]
            .as_str()
            .is_some_and(|name| name.contains("text"))
    }));
    run.write("/echo hi there");
    run.tap("send");
    run.wait("the answer", |run| run.shows("you said hi there"));
    run.write("/shrug well");
    run.tap("send");
    assert!(run.shows("well ¯"));
}

#[test]
fn search_finds_messages_and_jumps_to_them() {
    let mut run = start(None, "usual");
    run.simulator.back();
    run.tick();
    run.tap("guild-search");
    assert_eq!(run.frame().route, "search");
    assert!(run.shows("\"accessibilityLabel\":\"Pins\""));
    let depth = run.frame().depth;
    let field = run
        .node(|node| node["kind"] == "input")
        .expect("the search field");
    run.simulator.type_into(field, "build");
    run.tick();
    assert_eq!(
        (run.frame().route, run.frame().depth),
        ("search.results", depth)
    );
    assert!(run.shows("Messages, ("));
    let result = run.starting("search.result:");
    run.tap(&result);
    assert_eq!(run.frame().route, "search.preview");
    run.tap("search.preview.jump");
    assert_eq!(run.frame().route, "chat");
}

fn pressed_by(run: &mut Run, name: &str, value: &str) {
    let node = run
        .node(|node| node["props"][name] == value)
        .unwrap_or_else(|| panic!("no {name} {value} on {}", run.frame().route));
    assert!(run.frame().taps.contains(&node), "{value} takes no taps");
    assert!(run.simulator.touch(&[node], Touch::Tap), "{value} is dead");
    run.tick();
}

#[test]
fn forums_list_sort_open_and_take_posts() {
    let mut run = start(None, "usual");
    run.simulator.back();
    run.tick();
    run.tap("navigation.channel:1580000000000001005");
    assert_eq!(run.frame().route, "forum");

    let order = |run: &Run| {
        let tree = run.frame().tree.to_string();
        let first = tree.find("How do I hide").expect("a post");
        let second = tree.find("Theme colours reset").expect("a post");
        first > second && second < tree.find("Older Posts").expect("older posts")
    };

    assert!(order(&run));
    run.tap("Sort & View");
    run.tap("Date Posted");
    assert!(find_props(&run, "Date Posted", "accessibilityChecked") == json!(true));
    assert!(find_props(&run, "Recently Active", "accessibilityChecked") == json!(false));
    run.simulator.back();
    run.tick();
    let depth = run.frame().depth;

    pressed_by(&mut run, "key", "forum-post:1582100000000000001");
    assert_eq!((run.frame().route, run.frame().depth), ("post", depth + 1));
    assert!(run.shows("Forum Post") && run.shows("That worked, thank you!"));
    assert!(run.shows("\"OP\"") && run.shows("Send a message in"));
    run.tap("forum-follow");
    assert!(run.shows("Following"));
    run.write("glad it helped");
    run.tap("send");
    assert!(run.shows("glad it helped"));
    run.simulator.back();
    run.tick();
    assert_eq!(run.frame().route, "forum");
    assert!(run.shows("3 Comments"));

    pressed_by(&mut run, "accessibilityLabel", "New Post");
    let title = run.named("post-title");
    run.simulator.type_into(title, "Is this thing on?");
    run.tick();
    let message = run.named("post-message");
    run.simulator
        .type_into(message, "First post from the studio.");
    run.tick();
    pressed_by(&mut run, "accessibilityLabel", "Post");
    assert_eq!((run.frame().route, run.frame().depth), ("post", depth + 1));
    assert!(run.shows("Is this thing on?") && run.shows("First post from the studio."));
}

#[test]
fn posts_are_renamed_closed_and_deleted_by_moderators() {
    let mut run = start(None, "moderator");
    run.simulator
        .go_to("channel x 1582180000000000002")
        .expect("the post");
    run.tick();
    assert_eq!(run.frame().route, "post");
    run.tap("dm.header");
    assert_eq!(run.frame().route, "thread.details");
    pressed_by(&mut run, "accessibilityId", "Settings");
    assert_eq!(run.frame().route, "thread.settings");
    let field = run.named("channel.settings.name");
    run.simulator.type_into(field, "Colours reset");
    run.tick();
    pressed_by(&mut run, "accessibilityLabel", "Save");
    run.tap("Open Post");
    assert!(run.shows("\"Open Post\""));
    let thread = run.simulator.server().channels["1582180000000000002"].clone();
    assert_eq!(thread["name"], "Colours reset");
    assert_eq!(thread["thread_metadata"]["archived"], json!(true));
    run.tap("Delete Post");
    assert_eq!(run.frame().route, "forum");
    assert!(!run.shows("Colours reset"));
}

#[test]
fn direct_messages_and_friends_come_from_the_simulated_people() {
    let mut run = start(None, "usual");
    run.simulator.back();
    run.tick();
    run.tap("navigation.messages");
    assert_eq!(run.frame().route, "dms");
    let tree = run.frame().tree.to_string();
    let place = |name: &str| tree.find(&format!("{name} (direct message)")).expect(name);
    assert!(place("Juniper") < place("Sol") && place("Sol") < place("Beacon"));
    assert!(run.shows("You: oh that does look better :)"));

    pressed_by(&mut run, "accessibilityLabel", "Juniper (direct message)");
    assert_eq!(run.frame().route, "dm");
    assert!(run.shows("Message @Juniper") && run.shows("dm.call"));
    run.write("looking forward to it");
    run.tap("send");
    assert!(run.shows("looking forward to it"));

    run.tap("dm.header");
    assert_eq!(run.frame().route, "dm.details");
    assert!(run.shows("Members — 2"));
    run.tap("dm.details.peer");
    assert_eq!(run.frame().route, "profile");
    assert!(run.shows("Juniper"));
    pressed_by(&mut run, "accessibilityLabel", "Message");
    assert_eq!(run.frame().route, "dm");
    run.simulator.back();
    run.tick();
    assert!(run.shows("You: looking forward to it"));

    run.simulator.visit("you");
    run.tick();
    run.tap("Friends");
    assert_eq!(run.frame().route, "friends");
    assert!(
        run.shows("letter-J") && run.shows("letter-M") && !run.shows("row-1300000000030000104")
    );
    let search = run
        .node(|node| node["kind"] == "input" && node["props"]["placeholder"] == "Search")
        .expect("the search");
    run.simulator.type_into(search, "mar");
    run.tick();
    assert!(run.shows("letter-M") && !run.shows("letter-J"));
    run.tap("message-1300000000010000102");
    assert_eq!(run.frame().route, "dm");
    assert!(run.shows("thanks for the help earlier!"));
}

#[test]
fn notifications_follow_mentions_replies_and_friends() {
    let mut run = start(None, "usual");
    run.write("who wants to test?");
    run.tap("send");
    let mine = run.row("who wants to test?").1;

    let act = |run: &mut Run, mut act: Value| {
        act["user"] = json!("1300000000020000103");
        run.simulator.act_as(&act).expect("an act");
        run.tick();
    };

    act(
        &mut run,
        json!({ "kind": "message", "content": "me!", "reply": mine }),
    );
    act(
        &mut run,
        json!({ "kind": "message", "content": format!("<@{ME}> ping") }),
    );
    act(
        &mut run,
        json!({ "kind": "message", "content": "@everyone hello" }),
    );
    run.simulator.back();
    run.tick();
    run.tap("you_bar_notifications_button");
    assert_eq!(run.frame().route, "notifications");
    assert!(run.shows("Sol replied to you in Studio Lounge - chat: me!"));
    assert!(run.shows("Sol mentioned you in Studio Lounge - chat: @Nova ping"));
    assert!(run.shows("chat: @everyone hello"));
    assert!(run.shows("Juniper accepted your friend request."));

    run.tap("inbox.more");
    run.tap("inbox.filter.indirect");
    run.simulator.back();
    run.tick();
    assert!(!run.shows("chat: @everyone hello"));
    let item = run.starting("inbox.item:");
    run.tap(&item);
    assert_eq!(run.frame().route, "chat");
}

fn hold(run: &mut Run, content: &str) -> String {
    let (row, message) = run.row(content);
    assert!(run.simulator.touch(&[row], Touch::Hold));
    run.tick();

    message
}

#[test]
fn plugins_take_a_tap_or_double_tap_on_a_message() {
    let source = r#"
astral.events.on(astral.Event.MessagePress, fn(m)
	astral.ui.toast("pressed " .. m.message_id)
end)
astral.events.on(astral.Event.MessageDoublePress, fn(m)
	astral.ui.toast("doubled " .. m.message_id)
	return true
end)
"#;
    let mut run = start(Some(source), "usual");
    say(&mut run, "hey there");
    run.tick();
    let (row, message) = run.row("hey there");
    assert!(!run.simulator.happen(Input::Row {
        nodes: vec![row],
        twice: false
    }));
    run.tick();
    assert!(run.shows(&format!("pressed {message}")));
    assert!(run.simulator.happen(Input::Row {
        nodes: vec![row],
        twice: true
    }));
}

fn say(run: &mut Run, content: &str) {
    run.write(content);
    run.tap("send");
}

fn labelled(run: &Run, label: &str) -> i32 {
    run.node(|node| node["props"]["accessibilityLabel"] == label)
        .unwrap_or_else(|| panic!("nothing is called {label}"))
}

#[test]
fn my_messages_are_edited_in_the_composer() {
    let mut run = start(None, "usual");
    say(&mut run, "hey there");
    hold(&mut run, "hey there");
    run.tap("message.actions.edit");
    assert!(run.shows("Editing Message"));
    assert!(run.shows("\"value\":\"hey there\""));
    run.write("hello there");
    run.tap("send");
    assert!(!run.shows("Editing Message"));
    assert!(run.shows("hello there") && !run.shows("hey there"));
    assert!(run.shows("(edited)"));
}

#[test]
fn reactions_come_from_the_menu_and_say_who_reacted() {
    let mut run = start(None, "usual");
    say(&mut run, "look at this");
    hold(&mut run, "look at this");
    run.tap("message.actions.quick_reaction:unicode:1f389");
    let pill = labelled(&run, "🎉, 1 reactions, press to unreact");
    assert!(run.simulator.touch(&[pill], Touch::Hold));
    run.tick();
    assert_eq!(run.frame().route, "reactions");
    assert!(run.shows("\"text\":\"Nova\""));
    run.simulator.back();
    run.tick();
    hold(&mut run, "look at this");
    run.tap("message.actions.reactions");
    assert_eq!(run.frame().route, "reactions");
    assert!(run.shows(":tada:"));
    run.simulator.back();
    run.tick();
    let add = labelled(&run, "Add Reaction");
    assert!(run.simulator.touch(&[add], Touch::Tap));
    run.tick();
    assert_eq!(run.frame().route, "emoji");
}

#[test]
fn a_pinned_message_is_listed_and_unpinned() {
    let mut run = start(None, "moderator");
    say(&mut run, "read this first");
    hold(&mut run, "read this first");
    run.tap("message.actions.pin");
    assert!(run.shows(" to this channel. See all "));
    run.tap("dm.header");
    let pins = labelled(&run, "Pins");
    assert!(run.simulator.touch(&[pins], Touch::Tap));
    run.tick();
    assert!(run.shows("\"index\":2"));
    assert!(run.shows("read this first"));
    run.simulator.back();
    run.tick();
    hold(&mut run, "read this first");
    run.tap("message.actions.unpin");
    hold(&mut run, "read this first");
    assert!(run.shows("message.actions.pin\""));
}

#[test]
fn a_message_is_forwarded_to_a_person_with_a_note() {
    let mut run = start(None, "usual");
    hold(&mut run, "the new build looks");
    run.tap("message.actions.forward");
    assert_eq!(run.frame().route, "forward");
    let send = run.named("share-send");
    assert!(!run.frame().taps.contains(&send));
    let person = run.starting("share.destination.user:");
    run.tap(&person);
    let note = run.named("share-message");
    run.simulator.type_into(note, "what do you think?");
    run.tick();
    run.tap("share-send");
    assert_eq!(run.frame().route, "chat");
    let server = run.simulator.server();
    let sent: Vec<&Value> = server
        .messages
        .values()
        .flat_map(|messages| messages.values())
        .filter(|message| message["author"]["id"] == ME)
        .collect();
    assert!(
        sent.iter()
            .any(|message| message["message_snapshots"].is_array())
    );
    assert!(
        sent.iter()
            .any(|message| message["content"] == "what do you think?")
    );
}

#[test]
fn a_thread_grows_from_a_message() {
    let mut run = start(None, "usual");
    hold(&mut run, "the new build looks");
    run.tap("message.actions.create_thread");
    assert_eq!(run.frame().route, "thread.new");
    let name = run.named("thread.name");
    run.simulator.type_into(name, "Build talk");
    run.tick();
    run.write("what is new in it?");
    run.tap("send");
    assert_eq!(run.frame().route, "chat");
    assert!(run.shows("Started by "));
    assert!(run.shows("\"placeholder\":\"Message \\\""));
    assert!(run.shows("what is new in it?"));
    assert!(run.shows("the new build looks"));
    assert!(run.simulator.back());
    run.tick();
    assert_eq!(run.frame().route, "chat");
    assert!(run.shows(" started a thread: "));
    assert!(run.shows("1 Message\""));
    let card = run
        .node(|node| {
            node["props"]["key"]
                .as_str()
                .is_some_and(|key| key.starts_with("thread-card:"))
        })
        .expect("the thread's card");
    assert!(run.simulator.touch(&[card], Touch::Tap));
    run.tick();
    assert!(run.shows("Started by "));
    run.simulator.back();
    run.tick();
    run.tap("dm.header");
    let threads = run.named("threads.tab");
    assert!(run.simulator.touch(&[threads], Touch::Tap));
    run.tick();
    assert!(run.shows("JOINED THREADS - 1"));
    let row = run.starting("threads.row:");
    run.tap(&row);
    assert!(run.shows("what is new in it?"));
}

#[test]
fn a_group_is_gathered_from_friends() {
    let mut run = start(None, "usual");
    run.simulator.back();
    run.tick();
    run.tap("navigation.messages");
    run.tap("dm-new-message");
    assert_eq!(run.frame().route, "messages.new");
    assert!(run.shows("\"To:\"") && !run.shows("stickyHeader\":true"));
    assert!(run.shows("Search your friends") && run.shows("\"text\":\"Suggested\""));
    run.tap("new-group");
    assert_eq!(run.frame().route, "messages.group");
    assert!(run.shows("1 / 25 member limit"));

    for friend in ["Juniper", "Sol"] {
        pressed_by(&mut run, "accessibilityLabel", friend);
    }

    assert!(run.shows("3 / 25 member limit"));
    let create = labelled(&run, "Create");
    assert!(run.simulator.touch(&[create], Touch::Tap));
    run.tick();
    assert_eq!(run.frame().route, "dm");
    assert!(run.shows("3 Members"));
    assert!(run.shows("\"Message Juniper, Sol\""));
    assert!(run.shows("Welcome to the beginning of the Juniper, Sol group."));
}

#[test]
fn a_forum_is_filtered_by_its_tags() {
    let mut run = start(None, "usual");
    run.simulator.back();
    run.tick();
    run.tap("navigation.channel:1580000000000001005");
    run.tap("Tags");
    assert_eq!(run.frame().route, "forum.tags");
    assert!(run.shows("None Selected"));
    pressed_by(&mut run, "accessibilityLabel", "Themes");
    assert!(run.shows("1 Selected"));
    run.simulator.back();
    run.tick();
    assert!(run.shows("Theme colours reset") && !run.shows("How do I hide the gift"));

    run.tap("Tags");
    pressed_by(&mut run, "accessibilityLabel", "Clear");
    pressed_by(&mut run, "accessibilityLabel", "Solved");
    run.simulator.back();
    run.tick();
    assert!(run.shows("There are no posts with this tag yet!"));
}

const LINKS: &str = r#"
astral.time.after(50, fn()
	astral.ui.open("https://discord.com/channels/1575508337838006282/1580000000000001005")
	astral.ui.open("https://example.com/page")
end)
"#;

#[test]
fn a_discord_link_opens_inside_the_app() {
    let mut run = start(Some(LINKS), "usual");
    run.wait("the web page", |run| {
        run.effects
            .iter()
            .any(|effect| effect["url"] == "https://example.com/page")
    });
    assert_eq!(run.frame().route, "forum");
    assert!(
        run.effects
            .iter()
            .filter(|effect| effect["kind"] == "open")
            .count()
            == 1
    );
}

fn server_settings(scene: &str) -> Run {
    let mut run = start(None, scene);
    run.simulator.back();
    run.tick();
    run.tap("guild.menu");
    assert_eq!(run.frame().route, "server");

    run
}

#[test]
fn a_member_sees_only_the_server_rows_they_may_use() {
    let mut run = server_settings("usual");
    assert!(run.shows("Mark As Read") && run.shows("Leave Server"));
    assert!(!run.shows("Create Category") && !run.shows("Resume your server setup"));
    run.tap("Copy Server ID");
    assert!(
        run.effects
            .iter()
            .any(|effect| effect["text"] == "1575508337838006282")
    );
}

#[test]
fn a_moderator_renames_the_server_and_a_channel() {
    let mut run = server_settings("moderator");
    run.tap("tab-settings");
    assert_eq!(run.frame().route, "server.settings");
    run.tap("Overview");
    assert_eq!(run.frame().route, "server.overview");
    let name = labelled(&run, "Server Name");
    run.simulator.type_into(name, "orbit");
    run.tick();
    run.tap("Save");
    run.simulator.back();
    run.tick();
    assert!(run.shows("orbit"));
    run.tap("Close");
    assert_eq!(run.frame().route, "home");
    run.tap("guild.menu");
    run.tap("tab-settings");

    run.tap("Channels");
    pressed_by(&mut run, "key", "server-channel:1580000000000001005");
    assert_eq!(run.frame().route, "server.channel");
    let name = labelled(&run, "Channel Name");
    run.simulator.type_into(name, "renamed");
    run.tick();
    let slowmode = labelled(&run, "Slowmode Cooldown");
    run.simulator.slide(slowmode, 4.0);
    run.tick();
    assert!(run.shows("30 seconds"));
    run.tap("Save");
    run.simulator.back();
    run.tick();
    assert!(run.shows("renamed"));
}

#[test]
fn a_moderator_changes_what_a_role_may_do() {
    let mut run = server_settings("moderator");
    run.tap("tab-settings");
    run.tap("Roles");
    assert!(run.shows("Roles – "));
    run.tap("Create Role");
    assert_eq!(run.frame().route, "server.role");
    let name = labelled(&run, "Role name");
    run.simulator.type_into(name, "Helpers");
    run.tick();
    run.tap("Save");
    run.tap("role-tab-permissions");
    assert_eq!(run.frame().route, "server.permissions");
    run.tap("perm");
    run.tap("Save");
    run.simulator.back();
    run.tick();
    run.simulator.back();
    run.tick();
    assert!(run.shows("Helpers"));
    pressed_by(&mut run, "accessibilityLabel", "Helpers, 0 Members");
    assert_eq!(run.frame().route, "server.role");
}

#[test]
fn a_control_without_behaviour_says_so() {
    let mut run = start(None, "usual");
    run.simulator.visit("voice");
    run.tick();
    run.tap("panel-route");
    assert!(
        run.effects
            .iter()
            .any(|effect| effect["kind"] == "unsimulated"),
        "{:?}",
        run.effects
    );
}

fn text_node(run: &Run, shown: &str) -> i32 {
    run.node(|node| {
        node["props"]["spans"]
            .as_array()
            .is_some_and(|spans| spans.iter().any(|span| span["text"] == shown))
    })
    .unwrap_or_else(|| panic!("{shown} is not linked"))
}

#[test]
fn links_in_a_message_lead_where_they_say() {
    let mut run = start(None, "usual");
    say(
        &mut run,
        "see https://astral.llc/docs, [the list](https://astral.llc/addons) and ||hidden words||",
    );

    for (shown, url) in [
        ("https://astral.llc/docs", "https://astral.llc/docs"),
        ("the list", "https://astral.llc/addons"),
    ] {
        let node = text_node(&run, shown);
        run.effects.clear();
        run.simulator.tap_link(node, "1", shown);
        run.tick();
        assert!(
            run.effects
                .iter()
                .any(|effect| effect["kind"] == "open" && effect["url"] == url),
            "{shown}: {:?}",
            run.effects
        );
    }

    let hidden = text_node(&run, "hidden words");

    let covered = |run: &Run| {
        let mut nodes = Vec::new();
        visit(&run.frame().tree, &mut nodes);
        nodes
            .iter()
            .filter_map(|node| node["props"]["spans"].as_array())
            .flatten()
            .find(|span| span["text"] == "hidden words")
            .map(|span| span["link"].is_string())
    };

    assert_eq!(covered(&run), Some(true));
    run.simulator.tap_link(hidden, "5", "hidden words");
    run.tick();
    assert_eq!(covered(&run), Some(false));
}

#[test]
fn pressing_a_mention_opens_the_person() {
    let mut run = start(None, "usual");
    say(&mut run, &format!("hello <@{SOL}>"));
    let mut nodes = Vec::new();
    visit(&run.frame().tree, &mut nodes);
    let (node, shown) = nodes
        .iter()
        .rev()
        .find_map(|node| {
            let span = node["props"]["spans"]
                .as_array()?
                .iter()
                .find(|span| span["text"].as_str().is_some_and(|text| text.contains('@')))?;
            Some((
                i32::try_from(node["id"].as_i64()?).ok()?,
                span["text"].as_str()?.to_owned(),
            ))
        })
        .expect("a mention");
    run.simulator.tap_link(node, "1", &shown);
    run.tick();

    assert_eq!(run.frame().route, "profile");
}

fn journal_of(run: &mut Run) -> Vec<Value> {
    run.simulator
        .journal()
        .list(0)
        .iter()
        .map(|moment| json!(moment))
        .collect()
}

fn settle(run: &mut Run) {
    std::thread::sleep(Duration::from_millis(300));
    run.tick();
}

#[test]
fn the_journal_goes_back_to_what_was_on_the_screen() {
    let mut run = start(None, "usual");
    run.simulator.keep_journal(true);
    settle(&mut run);
    let composer = run.named("composer");
    run.simulator.happen(Input::Type {
        node: composer,
        text: "hello".into(),
    });
    run.tick();
    let send = run.named("send");
    run.simulator.happen(Input::Tap { nodes: vec![send] });
    settle(&mut run);

    let moments = journal_of(&mut run);
    let kinds: Vec<_> = moments
        .iter()
        .map(|moment| moment["cause"]["kind"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(&kinds[..3], ["phone", "type", "tap"]);
    assert_eq!(moments[2]["cause"]["control"]["identifier"], "send");

    let typed = moments[1]["id"].as_u64().expect("an id");
    let past = json!(run.simulator.journal().look(typed).expect("a screen"));
    assert!(
        past["frame"]["tree"]
            .to_string()
            .contains("\"value\":\"hello\"")
    );
    assert!(
        past["changes"]
            .to_string()
            .contains("\"value\":[\"\",\"hello\"]")
    );
    assert!(!run.frame().tree.to_string().contains("\"value\":\"hello\""));
}

#[test]
fn a_full_refresh_is_offered_a_smaller_target() {
    const PROBE: &str = "local wide = 0\nastral.ui.patch({ id = 'send' }, fn(node) return { border_width = 1, border_color = 0xFF000000 + wide } end)\nastral.ui.patch({ id = 'message-row' }, fn(node) return nil end)\nastral.time.every(200, fn() wide += 1 astral.ui.refresh() end)\n";
    let mut run = start(Some(PROBE), "usual");
    run.simulator.keep_journal(true);
    let composer = run.named("composer");
    run.simulator.happen(Input::Type {
        node: composer,
        text: "hello".into(),
    });
    let refreshed = (0..30)
        .find_map(|_| {
            settle(&mut run);

            journal_of(&mut run)
                .iter()
                .filter_map(|moment| moment["id"].as_u64())
                .filter_map(|id| run.simulator.journal().look(id)?.refreshed)
                .find(|refreshed| refreshed.changed > 0)
                .map(|refreshed| json!(refreshed))
        })
        .expect("a refresh that changed something");
    assert_eq!(refreshed["named"], json!(["send"]));
    assert_eq!(refreshed["smaller"]["kind"], "element");
    assert_eq!(refreshed["smaller"]["value"], "send");
    assert!(refreshed["asked"].as_u64() > refreshed["smaller"]["asked"].as_u64());
}

#[test]
fn the_journal_becomes_a_scenario() {
    let mut run = start(None, "usual");
    run.simulator.back();
    run.tick();
    run.simulator.keep_journal(true);
    settle(&mut run);

    for name in ["you_bar_profile_button", "you_tab_settings_button"] {
        let node = run.named(name);
        run.simulator.happen(Input::Tap { nodes: vec![node] });
        settle(&mut run);
    }

    run.simulator.happen(Input::Back);
    settle(&mut run);
    let written = write_scenario(
        run.simulator.journal(),
        &[],
        "walk",
        "studio-probe",
        0,
        u64::MAX,
    );
    assert_eq!(written.missed, Vec::<String>::new());
    let steps: Vec<_> = written
        .text
        .lines()
        .filter(|line| line.contains(" = "))
        .collect();
    assert_eq!(
        steps[..3],
        [
            "name = \"walk\"",
            "push = \"studio-probe\"",
            "press = \"you_bar_profile_button\"",
        ]
    );
    assert!(steps.contains(&"press = \"Back\""));
    assert!(steps.contains(&"press = \"you_tab_settings_button\""));
}

#[test]
fn a_scenario_repeats_gestures_and_what_others_do() {
    let source = r#"
astral.settings.section("General"):number("delay", "Delay", { min = 0, max = 10, default = 2 })
"#;
    let mut run = start(Some(source), "usual");
    run.simulator.keep_journal(true);
    settle(&mut run);
    let (row, _) = run.row("the new build looks");
    run.simulator.happen(Input::Hold { nodes: vec![row] });
    settle(&mut run);
    run.simulator.back();
    run.simulator.back();
    run.tick();
    run.tap("you_bar_profile_button");
    run.tap("you_tab_settings_button");
    run.tap("settings.row.astral.plugins");
    run.wait("the plugins", |run| {
        run.shows("astral.row.settings.plugin.")
    });
    let gear = run.starting("astral.row.settings.plugin.");
    run.tap(&gear);
    run.wait("the slider", |run| run.shows("astral.slider.10."));
    let slider = run.starting("astral.slider.10.");
    let node = run.named(&slider);
    run.simulator.happen(Input::Slide { node, value: 7.0 });
    settle(&mut run);
    run.simulator
        .act_as(&json!({ "user": SOL, "kind": "typing", "channel": null }))
        .expect("someone types");
    run.simulator
        .gateway(json!({ "op": 0, "t": "TYPING_START", "d": { "user_id": SOL } }));
    settle(&mut run);
    let written = write_scenario(
        run.simulator.journal(),
        &[],
        "walk",
        "studio-probe",
        0,
        u64::MAX,
    );
    let text = &written.text;

    assert_eq!(written.missed, Vec::<String>::new(), "{text}");
    assert!(
        text.contains("slide = \"astral.slider.10.number.delay\"\nto = 7.0\n"),
        "{text}"
    );
    assert!(text.contains("hold = "), "{text}");
    assert!(text.contains("person = { "), "{text}");
    assert!(text.contains("kind = \"typing\""), "{text}");
    assert!(text.contains("receive = \"TYPING_START\"\n"), "{text}");
    toml::from_str::<toml::Table>(text).expect("a TOML scenario");
}

#[test]
fn an_older_phone_lacks_the_newer_calls() {
    let source = "print(astral.api, astral.ui.motion == nil, astral.ui.toast ~= nil)";
    let mut run = start_on(Some(source), &[], "usual", Some("0.3.0"));
    let logs = ask(&mut run, "GET", "/logs", &Value::Null).to_string();
    assert!(logs.contains("0.3.0 true true"), "{logs}");
}

#[test]
fn addons_hear_the_phones_conditions() {
    let source = "for _, name in ipairs({'app.memory_warning', 'network.offline', 'network.online'}) do \
                  astral.events.on(name, function(event) print('heard ' .. event) end) end";
    let source = source.to_owned();
    let mut run = start(Some(&source), "usual");
    run.simulator.happen(Input::System {
        event: "app.memory_warning".into(),
    });
    run.simulator.set_network(Network::Offline);
    run.simulator.set_network(Network::Slow);
    run.tick();
    let logs = ask(&mut run, "GET", "/logs", &Value::Null).to_string();

    for event in ["app.memory_warning", "network.offline", "network.online"] {
        assert!(logs.contains(&format!("heard {event}")), "{logs}");
    }
}

#[test]
fn a_phone_started_offline_answers_nothing_from_the_first_line_on() {
    let source = "astral.discord.request({ method = 'GET', path = '/users/@me' }, function(response) print('answered ' .. tostring(response.ok)) end)";
    let choices = json!({ "scene": "usual", "network": "offline" });
    let mut run = start_set(Some(source), &[], &choices);
    run.tick();
    let logs = ask(&mut run, "GET", "/logs", &Value::Null).to_string();

    assert!(logs.contains("answered false"), "{logs}");
}

#[test]
fn addons_see_the_gateway_drop_and_resume_the_session() {
    let source = "astral.events.on('gateway', function(event) print('saw ' .. event.type .. ' ' .. tostring(event.sequence)) end, {'READY', 'RESUMED'})";
    let mut run = start(Some(source), "usual");

    for event in [
        "gateway.invalid_session.resumable",
        "gateway.reconnect",
        "gateway.invalid_session",
    ] {
        run.simulator.happen(Input::System {
            event: event.into(),
        });
    }

    run.tick();
    let logs = ask(&mut run, "GET", "/logs", &Value::Null).to_string();

    assert_eq!(logs.matches("saw RESUMED").count(), 2, "{logs}");
    assert!(logs.contains("saw READY"), "{logs}");
}

#[test]
fn a_gateway_message_injected_through_the_dev_route_reaches_addons_as_if_received() {
    let source = "astral.events.on('gateway', function(event) print('injected ' .. event.type) end, {'TYPING_START'})";
    let mut run = start(Some(source), "usual");

    let injected = ask(
        &mut run,
        "POST",
        "/gateway",
        &json!({
            "op": 0, "s": 5, "t": "TYPING_START",
            "d": { "user_id": SOL, "channel_id": "1300000000000000201" },
        }),
    );
    assert_eq!(injected["queued"], true, "{injected}");
    run.tick();
    run.tick();

    let logs = ask(&mut run, "GET", "/logs", &Value::Null).to_string();
    assert!(logs.contains("injected TYPING_START"), "{logs}");
}

#[test]
fn what_an_addon_changed_leads_back_to_it() {
    let source = r#"
        astral.ui.patch("message-row", function() return { opacity = 0.5 } end)
        astral.ui.style_text(function(context)
            if context.kind == "message" then return { color = 0xFF123456 } end
        end)
        astral.ui.insert("message-row", function() return { type = "text", text = "from the addon" } end)
    "#;
    let mut run = start(Some(source), "usual");
    settle(&mut run);

    let logs = ask(&mut run, "GET", "/logs", &Value::Null).to_string();
    let shown = run
        .node(|node| node["props"]["text"].to_string().contains("from the addon"))
        .unwrap_or_else(|| panic!("{logs}"));
    let answer = run.simulator.why(shown.into());
    assert_eq!(answer.target.as_deref(), Some("message-row"));
    let added = answer.steps;
    assert!(added[0].added);
    assert_eq!(added[0].by[0].addon, "studio.probe");
    assert_eq!(added[0].by[0].way, "astral.ui.insert");
    let row = added
        .iter()
        .flat_map(|step| &step.changes)
        .find(|change| change.property == "opacity")
        .expect("the row's opacity");
    assert_eq!(
        (&row.from, &row.to),
        (&Value::Null, &serde_json::json!(0.5))
    );
    assert_eq!(row.by[0].addon, "studio.probe");

    let coloured = run
        .node(|node| node["props"].to_string().contains("123456"))
        .expect("a coloured message");
    let steps = run.simulator.why(coloured.into()).steps;
    let color = &steps[0].changes[0];
    assert_eq!(color.by[0].way, "style_text");
}

#[test]
fn an_inserted_node_leads_back_to_the_table_that_made_it() {
    let source = r#"
        local function badge(text) return { type = "text", text = text } end
        astral.ui.insert("message-row", function()
            return { type = "view", children = { badge("first badge"), badge("second badge") } }
        end)
    "#;
    let mut run = start(Some(source), "usual");
    settle(&mut run);

    let first = run
        .node(|node| node["props"]["text"].to_string().contains("first badge"))
        .expect("the first badge");
    let placed = run.simulator.why(first.into()).placed.expect("its place");
    assert_eq!(placed.addon, "studio.probe");
    assert!(source[placed.offset..].starts_with(r#"{ type = "text", text = text }"#));
    assert_eq!(placed.node, i64::from(first));
    assert!(placed.nodes.len() >= 2, "{placed:?}");
    assert_eq!(placed.nodes.len() % 2, 0, "{placed:?}");
}

#[test]
fn what_an_addon_uses_that_the_phone_cannot_vouch_for_is_named() {
    let mut run = start(
        Some(
            r#"
astral.ai.available()
astral.discord.request({ method = "GET", path = "/quests/@me" }, fn() end)
"#,
        ),
        "",
    );

    for _ in 0..20 {
        run.tick();
        std::thread::sleep(Duration::from_millis(10));
    }

    let named: Vec<&str> = run
        .effects
        .iter()
        .filter(|effect| effect["kind"] == "unsupported")
        .filter_map(|effect| effect["name"].as_str())
        .collect();
    assert_eq!(named, ["on-device AI", "GET /quests/@me"]);
}

#[test]
fn a_styler_reaches_the_messages_shown_and_lets_go_of_them() {
    let mut run = start(None, "");
    let coloured = |run: &Run| run.frame().tree.to_string().matches("123456").count();

    let push = |run: &mut Run, main: &str| {
        ask(
            run,
            "PUT",
            "/plugin",
            &json!({ "manifest": MANIFEST, "main": main }),
        );
        run.tick();
    };

    push(
        &mut run,
        r#"
astral.ui.style_text(fn(node)
	if node.kind == "message" then return { color = 0xFF123456 } end
end)
"#,
    );
    run.wait("coloured messages", |run| coloured(run) > 0);
    push(&mut run, "print('plain')");
    run.wait("plain messages", |run| coloured(run) == 0);
}

fn label(run: &Run, id: &str) -> String {
    let node = run.named(id);
    let mut found = Vec::new();
    visit(&run.frame().tree, &mut found);

    found
        .into_iter()
        .find(|shown| shown["id"] == node)
        .and_then(|shown| shown["props"]["accessibilityLabel"].as_str())
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn the_emoji_picker_opens_on_people_and_searches() {
    let mut run = start(None, "usual");
    run.tap("composer.expressions");
    assert!(run.shows("\"People\""));
    assert!(!run.shows("expression-shelf:favorites"));

    run.tap("expression.category:food");
    assert!(
        run.effects
            .iter()
            .any(|effect| effect["message"] == "expression-shelf:food")
    );

    let field = run.named("expression.search");
    run.simulator.type_into(field, "octopus");
    run.tick();
    assert!(!run.shows("expression.emoji:unicode:1f600\""));
    run.tap("expression.emoji:unicode:1f419");
    assert_eq!(run.effects.last().expect("an effect")["text"], "🐙 ");
}

#[test]
fn a_held_emoji_becomes_a_favorite() {
    let mut run = start(None, "usual");
    run.tap("composer.expressions");
    let grin = run.named("expression.emoji:unicode:1f600");
    assert!(run.simulator.touch(&[grin], Touch::Hold));
    run.tick();
    assert!(run.shows(":grinning:"));
    assert_eq!(label(&run, "emoji-favorite"), "Favorite Emoji");

    run.tap("emoji-favorite");
    assert_eq!(run.frame().route, "emoji");
    assert!(run.shows("\"Favorites\""));
}

#[test]
fn a_gif_and_a_sticker_are_sent_from_the_picker() {
    let mut run = start(None, "usual");
    run.tap("composer.expressions");
    run.tap("xp-tabs-control:segment:1");
    let category = run
        .node(|node| node["props"]["accessibilityLabel"] == "Category, duh")
        .expect("a category");
    assert!(run.simulator.touch(&[category], Touch::Tap));
    run.tick();
    assert_eq!(run.frame().route, "emoji.gifs.found");

    let gif = run
        .node(|node| {
            node["children"][0]["children"][0]["props"]["uri"]
                .as_str()
                .is_some_and(|uri| uri.contains("duh-well-duh"))
        })
        .expect("a gif");
    assert!(run.simulator.touch(&[gif], Touch::Tap));
    run.tick();
    run.tick();
    assert_eq!(run.frame().route, "chat");
    assert!(run.shows("duh-well-duh"));

    run.tap("composer.expressions");
    run.tap("xp-tabs-control:segment:2");
    assert!(!run.shows("Basil"));
    let sticker = run.starting("expression.sticker:");
    run.tap(&sticker);
    run.tick();
    assert_eq!(run.frame().route, "chat");
    assert!(run.shows(&sticker.replace("expression.", "")));
}

#[test]
fn a_theme_picked_in_the_settings_is_worn() {
    let mut run = start(None, "usual");
    assert!(run.simulator.open("settings.appearance.theme"));
    run.tick();
    run.tap("settings.appearance.theme:2");
    assert_eq!(
        run.effects.last().expect("an effect"),
        &json!({ "kind": "theme", "theme": "light" })
    );
    run.tap("settings.appearance.theme:122");
    assert_eq!(
        run.effects.last().expect("an effect")["theme"],
        "blurple_twilight"
    );
}

#[test]
fn a_tapped_channel_is_highlighted_before_its_chat_opens() {
    let mut run = start(None, "usual");
    run.simulator.back();
    run.tick();

    let (node, channel) = {
        let mut found = Vec::new();
        visit(&run.frame().tree, &mut found);
        found
            .into_iter()
            .filter_map(|node| {
                let channel = node["props"]["accessibilityId"]
                    .as_str()?
                    .strip_prefix("navigation.channel:")?;
                let id = i32::try_from(node["id"].as_i64()?).ok()?;

                (node["props"]["accessibilitySelected"] != true).then(|| (id, channel.to_owned()))
            })
            .next()
            .expect("another channel")
    };

    run.frames.clear();
    assert!(run.simulator.touch(&[node], Touch::Tap));
    run.tick();

    let home = run.frames.first().expect("a frame");
    assert_eq!(home.route, "home");
    let mut found = Vec::new();
    visit(&home.tree, &mut found);
    let picked = found
        .into_iter()
        .find(|node| {
            node["props"]["accessibilityId"] == format!("navigation.channel:{channel}").as_str()
        })
        .expect("the channel");
    assert_eq!(picked["props"]["accessibilitySelected"], true);
    assert_ne!(run.frame().route, "home");
}

fn hold_channel(run: &mut Run, name: &str) -> String {
    let wanted = format!("{name} (text channel)");
    let mut found = Vec::new();
    visit(&run.frame().tree, &mut found);
    let row = found
        .into_iter()
        .find(|node| node["props"]["accessibilityLabel"] == wanted.as_str())
        .expect("the channel's row");
    let id = i32::try_from(row["id"].as_i64().expect("an id")).expect("a small id");
    let channel = row["props"]["accessibilityId"]
        .as_str()
        .expect("a name")
        .trim_start_matches("navigation.channel:")
        .to_owned();
    assert!(run.simulator.touch(&[id], Touch::Hold));
    run.tick();

    channel
}

fn channel_names(run: &Run) -> Vec<String> {
    let mut found = Vec::new();
    visit(&run.frame().tree, &mut found);

    found
        .into_iter()
        .filter_map(|node| node["props"]["accessibilityLabel"].as_str())
        .filter_map(|label| label.strip_suffix(" (text channel)"))
        .map(str::to_owned)
        .collect()
}

fn opacity_of(run: &Run, channel: &str) -> Value {
    find_props(run, &format!("navigation.channel:{channel}"), "opacity")
}

#[test]
fn a_held_channel_opens_its_menu_and_is_muted() {
    let mut run = start(None, "usual");
    run.simulator.back();
    run.tick();
    let name = channel_names(&run).pop().expect("a channel");
    let channel = hold_channel(&mut run, &name);
    assert_eq!(run.frame().route, "channel.menu");
    assert!(run.shows(&format!("#{name}")));
    assert!(run.shows("Add to Favorites"));
    assert!(!run.shows("Edit Channel"));

    run.tap("Mute Channel");
    assert_eq!(run.frame().route, "channel.mute");
    assert!(!run.shows("Use Category Default"));
    run.tap("For 1 Hour");
    run.tick();
    assert_eq!(run.frame().route, "home");
    assert_eq!(opacity_of(&run, &channel), 0.3);

    hold_channel(&mut run, &name);
    run.tap("Unmute Channel");
    run.tick();
    assert!(opacity_of(&run, &channel).is_null());
}

#[test]
fn a_held_channel_is_copied_favorited_and_its_notifications_change() {
    let mut run = start(None, "usual");
    run.simulator.back();
    run.tick();
    let name = channel_names(&run).pop().expect("a channel");
    let channel = hold_channel(&mut run, &name);
    run.tap("Copy Channel ID");
    assert!(
        run.effects
            .contains(&json!({ "kind": "clipboard", "text": channel }))
    );

    hold_channel(&mut run, &name);
    run.tap("Add to Favorites");
    hold_channel(&mut run, &name);
    assert!(run.shows("Remove from Favorites"));

    run.tap("Notification Settings");
    assert_eq!(run.frame().route, "channel.notifications");
    assert_eq!(find_props(&run, "level-3", "accessibilityChecked"), true);
    run.tap("level-2");
    assert_eq!(find_props(&run, "level-2", "accessibilityChecked"), true);
    assert_eq!(find_props(&run, "level-3", "accessibilityChecked"), false);
}

#[test]
fn a_moderator_edits_a_held_channel() {
    let mut run = start(None, "moderator");
    run.simulator.back();
    run.tick();
    let name = channel_names(&run).pop().expect("a channel");
    hold_channel(&mut run, &name);
    run.tap("Edit Channel");
    assert_eq!(run.frame().route, "server.channel");
}

#[test]
fn a_held_conversation_is_closed() {
    let mut run = start(None, "usual");
    run.simulator.back();
    run.tick();
    run.tap("navigation.messages");
    let row = run.starting("dm.row:");
    let node = run.named(&row);
    assert!(run.simulator.touch(&[node], Touch::Hold));
    run.tick();
    assert_eq!(run.frame().route, "channel.menu.direct");
    assert!(run.shows("Mute Conversation"));
    run.tap("Close DM");
    run.tick();
    assert!(!run.shows(&row));
}

#[test]
fn a_held_category_is_marked_as_read() {
    let mut run = start(None, "usual");
    run.simulator.back();
    run.tick();
    let row = run.starting("navigation.category:");
    let node = run.named(&row);
    assert!(run.simulator.touch(&[node], Touch::Hold));
    run.tick();
    assert_eq!(run.frame().route, "channel.menu.category");
    assert!(run.shows("Mute Category"));
    run.tap("Mark As Read");
    run.tick();
    assert_eq!(run.frame().route, "home");
}

#[test]
fn a_held_server_opens_its_popover() {
    let mut run = start(None, "usual");
    run.simulator.back();
    run.tick();
    let icon = run.starting("navigation.server:");
    let node = run.named(&icon);
    assert!(run.simulator.touch(&[node], Touch::Hold));
    run.tick();
    assert_eq!(run.frame().route, "channel.menu.server");
    run.tap("More Options");
    run.tick();
    assert_eq!(run.frame().route, "server");
}

#[test]
fn a_new_status_shows_in_the_bar() {
    let mut run = start(None, "usual");
    run.simulator.visit("home");
    run.tick();
    run.tap("you_bar_profile_button");
    let name = run
        .node(|node| {
            node["props"]["accessibilityHint"]
                .as_str()
                .is_some_and(|hint| hint.ends_with("Account Settings"))
        })
        .expect("the own name");
    assert!(run.simulator.touch(&[name], Touch::Tap));
    run.tick();
    assert_eq!(run.frame().route, "account");
    assert!(!run.shows("Developer Tools"));
    run.tap("Do Not Disturb");
    assert_eq!(
        find_props(&run, "Do Not Disturb", "accessibilityChecked"),
        true
    );
    assert_eq!(find_props(&run, "Idle", "accessibilityChecked"), false);

    run.simulator.visit("home");
    run.tick();
    assert!(run.shows("res://rn_status_dnd"));
    assert!(run.shows("\"text\":\"Do Not Disturb\""));
}

#[test]
fn friends_are_invited_to_the_server() {
    let mut run = start(None, "usual");
    run.simulator.visit("home");
    run.tick();
    run.tap("guild-invite");
    assert_eq!(run.frame().route, "invite");
    assert!(run.shows("Your invite link expires in 30 days."));
    let button = run.starting("invite-send-");
    run.tap(&button);
    run.tick();
    assert!(run.shows("\"Sent\""));
    assert!(
        run.simulator
            .server()
            .messages
            .values()
            .flat_map(|messages| messages.values())
            .any(|message| message["content"] == "https://discord.gg/astral")
    );
}

#[test]
fn members_see_an_empty_event_list() {
    let mut run = start(None, "usual");
    run.simulator.visit("home");
    run.tick();
    run.tap("guild-events");
    assert_eq!(run.frame().route, "events");
    assert!(run.shows("There are no upcoming events."));
    assert!(!run.shows("Schedule an event for any planned activity"));
}

#[test]
fn a_bookmarked_message_is_listed_and_opened() {
    let mut run = start(None, "usual");
    say(&mut run, "keep this one");
    run.tick();
    let message = hold(&mut run, "keep this one");
    run.tap("message.actions.bookmark_save");
    hold(&mut run, "keep this one");
    assert!(run.shows("Remove Bookmark"));

    run.simulator.visit("home");
    run.tick();
    run.tap("you_bar_notifications_button");
    run.tap("inbox.saved");
    assert_eq!(run.frame().route, "bookmarks");
    assert!(run.shows("keep this one"));
    let card = run.starting("for-later-item:");
    assert!(card.ends_with(&message));
    run.tap(&card);
    assert_eq!(run.frame().route, "chat");
}

#[test]
fn a_friend_request_goes_out_by_username() {
    let mut run = start(None, "usual");
    let name = run
        .simulator
        .server()
        .users
        .iter()
        .find(|(id, _)| {
            **id != run.simulator.server().me
                && !run.simulator.server().relationships.contains_key(*id)
        })
        .and_then(|(_, user)| user["username"].as_str().map(str::to_owned))
        .expect("a stranger");
    let known = run.simulator.server().relationships.len();
    run.simulator.visit("friends.username");
    run.tick();
    let field = run
        .node(|node| node["props"]["placeholder"] == "Enter a username")
        .expect("a field");
    run.simulator.type_into(field, &name);
    run.tick();
    run.tap("add-friend-send");
    assert_eq!(run.simulator.server().relationships.len(), known + 1);
}

#[test]
fn a_friend_request_is_answered_from_notifications() {
    let mut run = start(None, "usual");

    let act = |run: &mut Run, user: &str, tie: &str| {
        run.simulator
            .act_as(&json!({ "user": user, "kind": "tie", "tie": tie }))
            .expect("an act");
        run.tick();
    };

    let (juniper, sol) = ("1300000000015000101", "1300000000020000103");

    for user in [juniper, sol] {
        act(&mut run, user, "none");
        act(&mut run, user, "requested");
    }

    run.simulator.back();
    run.tick();
    run.tap("you_bar_notifications_button");
    assert!(run.shows("Juniper sent you a friend request."));
    run.tap(&format!("inbox.accept:{juniper}"));
    run.tap(&format!("inbox.ignore:{sol}"));

    assert_eq!(run.simulator.server().relationship(juniper), 1);
    assert_eq!(run.simulator.server().relationship(sol), 0);
    assert!(run.shows("Juniper accepted your friend request."));
    assert!(!run.shows("sent you a friend request."));
}

#[test]
fn a_voice_channel_lists_who_is_in_it() {
    let mut run = start(None, "usual");
    let voice = run
        .simulator
        .server()
        .channels
        .iter()
        .find(|(_, channel)| channel["type"] == 2)
        .map(|(id, _)| id.clone())
        .expect("a voice channel");

    let act = |run: &mut Run, voice: &str| {
        run.simulator
            .act_as(&json!({
                "user": "1300000000020000103", "kind": "voice", "voice": voice, "muted": true, "stream": true,
            }))
            .expect("an act");
        run.tick();
    };

    act(&mut run, &voice);
    run.simulator.back();
    run.tick();
    assert!(run.shows("Sol, muted, live"));

    act(&mut run, "");
    assert!(!run.shows("Sol, muted"));
}

const LOUNGE_VOICE: &str = "1580000000000001004";
const JUNIPER: &str = "1300000000015000101";

fn pass(run: &mut Run, milliseconds: i64) {
    let until = run.simulator.server().now_ms + milliseconds;

    while run.simulator.server().now_ms < until {
        let next = run.simulator.server().now_ms + 250;
        run.tick_at(next as f64);
    }
}

fn sounds(run: &mut Run) -> Vec<String> {
    std::mem::take(&mut run.effects)
        .iter()
        .filter(|effect| effect["kind"] == "callSound")
        .filter_map(|effect| effect["name"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn a_voice_channel_is_joined_muted_and_left() {
    let mut run = start(None, "usual");
    let seat = |run: &Run| run.simulator.server().voices.get(ME).cloned();
    run.simulator
        .act_as(&json!({ "user": JUNIPER, "kind": "voice", "voice": LOUNGE_VOICE }))
        .expect("an act");
    run.simulator.back();
    run.tick();
    run.tap(&format!("navigation.channel:{LOUNGE_VOICE}"));
    assert_eq!(run.frame().route, "voice");
    assert!(run.shows("Juniper") && run.shows("Join Voice") && seat(&run).is_none());

    run.tap("prejoin-join");
    assert_eq!(seat(&run).expect("a seat")["channel_id"], LOUNGE_VOICE);
    assert!(run.shows("tile-clip-1300000000015000101") && run.shows("Disconnect"));
    assert!(!run.shows("voice-invite-cta-row"));

    run.tap("panel-mute");
    assert_eq!(seat(&run).expect("a seat")["self_mute"], true);
    assert!(run.shows("Unmute"));
    run.tap("call.deafen");
    assert_eq!(seat(&run).expect("a seat")["self_deaf"], true);

    run.tap("panel-close");
    assert_eq!(run.frame().route, "home");
    assert!(run.shows("Return to call, Juniper"));
    run.tap("voice.pip.expand");
    assert_eq!(run.frame().route, "voice");
    assert!(!run.shows("voice.pip.expand"));

    run.tap("panel-leave");
    assert!(seat(&run).is_none());
    assert_eq!(run.frame().route, "home");
    assert!(!run.shows("voice.pip.expand"));
    assert_eq!(
        sounds(&mut run),
        ["user_join", "mute", "deafen", "disconnect"]
    );
}

const HOLDS_CALLS_BACK: &str = r#"
local held = false

astral.events.on(astral.Event.GatewaySend, fn(frame)
	if not held then
		held = true
		local seat = frame.data
		seat.self_mute = true
		astral.time.after(200, || -> astral.gateway.send(4, seat))
		return false
	end
end, { "4" })
"#;

#[test]
fn an_addon_may_hold_a_call_back_and_join_it_later() {
    let mut run = start(Some(HOLDS_CALLS_BACK), "usual");
    let seat = |run: &Run| run.simulator.server().voices.get(ME).cloned();
    run.tap(&format!("navigation.channel:{LOUNGE_VOICE}"));
    run.tap("prejoin-join");
    assert_eq!((seat(&run), sounds(&mut run)), (None, Vec::new()));

    run.wait("a seat", |run| seat(run).is_some());
    assert_eq!(seat(&run).expect("a seat")["self_mute"], true);
    assert_eq!(sounds(&mut run), ["user_join"]);
}

#[test]
fn people_in_a_call_take_turns_and_sound_from_their_tile() {
    let mut run = start(None, "usual");

    let act = |run: &mut Run, act: Value| {
        run.simulator.act_as(&act).expect("an act");
        run.tick();
    };

    for user in [JUNIPER, "1300000000020000103", "1300000000010000102"] {
        act(
            &mut run,
            json!({ "user": user, "kind": "voice", "voice": LOUNGE_VOICE, "muted": user == JUNIPER }),
        );
    }

    run.simulator.back();
    run.tick();
    run.tap(&format!("navigation.channel:{LOUNGE_VOICE}"));
    run.tap("prejoin-join");
    run.effects.clear();
    pass(&mut run, 60_000);
    let heard: Vec<Value> = run
        .effects
        .iter()
        .filter(|effect| effect["kind"] == "call")
        .flat_map(|effect| effect["speakers"].as_array().cloned().unwrap_or_default())
        .collect();

    assert!(heard.len() > 8, "{}", heard.len());
    assert!(
        heard
            .iter()
            .all(|speaker| speaker["id"] != JUNIPER && speaker["id"] != ME)
    );
    assert!(
        heard
            .iter()
            .any(|speaker| speaker["place"][0].as_f64() < Some(-0.1))
    );
    assert!(
        heard
            .iter()
            .any(|speaker| speaker["place"][0].as_f64() > Some(0.1))
    );

    act(
        &mut run,
        json!({ "user": "1300000000020000103", "kind": "speak", "speaking": true }),
    );
    assert!(run.shows("tile-speaking"));
    run.tap("call.deafen");
    let last = run
        .effects
        .iter()
        .rfind(|effect| effect["kind"] == "call")
        .expect("what is heard");
    assert_eq!(last["speakers"], json!([]));
}

#[test]
fn a_friend_is_called_from_a_direct_message() {
    let mut run = start(None, "usual");
    run.simulator.back();
    run.tick();
    run.tap("navigation.messages");
    pressed_by(&mut run, "accessibilityLabel", "Juniper (direct message)");
    run.tap("dm.call");
    assert_eq!(run.frame().route, "voice");
    assert!(run.shows("Juniper, ringing"));

    let ringing = |run: &Run| {
        run.effects
            .iter()
            .rfind(|effect| effect["kind"] == "call")
            .map(|effect| effect["ringing"].clone())
    };

    assert_eq!(ringing(&run), Some(json!(true)));

    pass(&mut run, 5_000);
    assert_eq!(ringing(&run), Some(json!(false)));
    assert!(!run.shows("Juniper, ringing") && run.shows("Juniper"));

    run.tap("panel-leave");
    pass(&mut run, 500);
    assert_eq!(run.frame().route, "dm");
    assert!(run.simulator.server().voices.is_empty());
    assert!(run.shows("started a call that lasted 1 minute."));
}

#[test]
fn a_call_rings_through_a_notification_while_the_phone_is_locked() {
    let mut run = start(None, "usual");

    let sent = |run: &mut Run, kind: &str| {
        std::mem::take(&mut run.effects)
            .into_iter()
            .find(|effect| effect["kind"] == kind)
    };

    run.simulator.announce("app.background");
    run.simulator
        .act_as(&json!({ "user": JUNIPER, "kind": "ring" }))
        .expect("an act");
    run.tick();
    let shown = sent(&mut run, "notification").expect("a notification");
    assert_eq!(shown["title"], "Juniper");
    assert_eq!(shown["payload"]["body"], "Incoming Call\u{2026}");

    run.simulator.announce("app.foreground");
    run.tap("call.decline");
    pass(&mut run, 500);
    let taken = sent(&mut run, "dismissNotifications").expect("no notification");
    assert_eq!(taken["spec"]["group"], shown["payload"]["group"]);
}

#[test]
fn a_ringing_friend_is_answered_or_declined() {
    let mut run = start(None, "usual");

    let ring = |run: &mut Run| {
        run.simulator
            .act_as(&json!({ "user": JUNIPER, "kind": "ring" }))
            .expect("an act");
        run.tick();
    };

    ring(&mut run);
    assert!(run.shows("Incoming call from Juniper"));
    run.tap("call.decline");
    pass(&mut run, 500);
    assert!(!run.shows("Incoming call from Juniper"));
    assert!(run.simulator.server().calls.is_empty());

    ring(&mut run);
    run.tap("call.accept");
    assert_eq!(run.frame().route, "voice");
    assert!(!run.shows("Incoming call from Juniper") && run.shows("Juniper"));
    assert_eq!(run.simulator.server().voices.len(), 2);

    run.tap("panel-close");
    run.simulator
        .act_as(&json!({ "user": "1300000000020000103", "kind": "ring" }))
        .expect("an act");
    run.tick();
    assert!(run.shows("voice.pip.expand") && run.shows("Incoming call from Sol"));
}

#[test]
fn reminders_and_scheduled_messages_open_from_notifications() {
    let mut run = start(None, "usual");
    run.simulator.visit("home");
    run.tick();
    run.tap("you_bar_notifications_button");
    run.tap("inbox.reminders");
    assert_eq!(run.frame().route, "reminders");
    run.tap("Close");
    assert_eq!(run.frame().route, "notifications");
    run.tap("inbox.more");
    run.tap("Scheduled Messages");
    assert_eq!(run.frame().route, "scheduled");
    assert!(run.shows("Send it at the perfect moment"));
}

#[test]
fn a_custom_status_shows_under_the_name() {
    let mut run = start(None, "usual");
    run.simulator.visit("status");
    run.tick();
    let field = labelled(&run, "Custom Status");
    run.simulator.type_into(field, "Testing addons");
    run.tick();
    pressed_by(&mut run, "accessibilityLabel", "Save");
    run.simulator.visit("home");
    run.tick();
    assert!(run.shows("Testing addons"));
    run.simulator.visit("status");
    run.tick();
    run.tap("custom-status-delete-row");
    run.simulator.visit("home");
    run.tick();
    assert!(!run.shows("Testing addons"));
}

#[test]
fn a_new_display_name_shows_in_the_profile_bar() {
    let mut run = start(None, "usual");
    run.simulator.visit("profile.edit");
    run.tick();
    let field = labelled(&run, "Display Name");
    run.simulator.type_into(field, "Vega");
    run.tick();
    pressed_by(&mut run, "accessibilityLabel", "Save");
    run.simulator.visit("home");
    run.tick();
    assert!(run.shows("Vega"));
}

#[test]
fn the_channel_browser_lists_the_servers_channels() {
    let mut run = start(None, "usual");
    run.simulator.visit("server.browse");
    run.tick();
    assert!(run.shows("Follow Category"));
    assert!(run.shows("chat"));
    let field = run.named("Search");
    run.simulator.type_into(field, "no such channel");
    run.tick();
    assert!(!run.shows("Follow Category"));
}

#[test]
fn every_server_settings_row_opens_its_page() {
    for (row, route) in [
        ("Integrations", "server.integrations"),
        ("Server Tag", "server.tag"),
        ("Server Template", "server.template"),
        ("Emoji", "server.emoji"),
        ("Stickers", "server.stickers"),
        ("Invites", "server.invites"),
        ("AutoMod", "server.automod"),
        ("Audit Log", "server.audit"),
        ("Bans", "server.bans"),
        ("Security", "server.security"),
        ("Community Settings", "server.community"),
    ] {
        let mut run = server_settings("moderator");
        run.tap("tab-settings");
        run.tap(row);
        assert_eq!(run.frame().route, route);
        run.tap("Back");
        assert_eq!(run.frame().route, "server.settings");
    }
}

#[test]
fn a_role_takes_a_picked_color_and_lists_its_members() {
    let mut run = server_settings("moderator");
    run.tap("tab-settings");
    run.tap("Roles");
    run.tap("Create Role");
    run.tap("role-color");
    assert_eq!(run.frame().route, "server.role.color");
    pressed_by(&mut run, "accessibilityLabel", "Teal");
    let save = run.starting("role-color-sheet-");
    run.tap(&save);
    assert_eq!(run.frame().route, "server.role");
    assert!(run.shows("#1abc9c"));
    run.tap("role-tab-members");
    assert_eq!(run.frame().route, "server.role.members");
    assert!(!run.shows("\"accessibilityId\":\"member-"));
}

#[test]
fn a_search_filter_narrows_the_results() {
    let mut run = start(None, "usual");
    run.simulator.visit("search");
    run.tick();
    run.tap("search.filters");
    assert_eq!(run.frame().route, "search.filters");
    run.tap("menu-row-2");
    assert_eq!(run.frame().route, "search.has");
    pressed_by(&mut run, "accessibilityLabel", "image");
    assert_eq!(run.frame().route, "search.results");
    assert!(run.shows("has:image"));
}

#[test]
fn buttons_lead_to_the_pages_they_name() {
    for (from, label, to) in [
        ("home", "Favorites", "favorites"),
        ("you", "Edit Profile", "profile.edit"),
        ("you", "Edit custom status", "status"),
    ] {
        let mut run = start(None, "usual");
        run.simulator.visit(from);
        run.tick();
        pressed_by(&mut run, "accessibilityLabel", label);
        assert_eq!(run.frame().route, to);
    }
}

#[test]
fn muting_the_server_renames_the_row() {
    let mut run = start(None, "usual");
    run.simulator.visit("server.notifications");
    run.tick();
    assert!(label(&run, "notify-mute").starts_with("Mute "));
    run.tap("notify-mute");
    assert!(label(&run, "notify-mute").starts_with("Unmute "));
}

#[test]
fn favorites_hold_the_favorited_channels() {
    let mut run = start(None, "usual");
    run.simulator.visit("favorites");
    run.tick();
    assert!(channel_names(&run).is_empty());
}

#[test]
fn a_setting_is_chosen_from_a_sheet() {
    let mut run = server_settings("moderator");
    run.tap("tab-settings");
    run.tap("Overview");
    run.tap("Channel");
    assert_eq!(run.frame().route, "choice");
    assert!(run.shows("No System Messages"));
    run.tap("none");
    assert_eq!(run.frame().route, "server.overview");
    assert_eq!(label(&run, "Channel"), "Channel, No System Messages");
}

#[test]
fn the_community_language_is_saved_at_once() {
    let mut run = server_settings("moderator");
    run.tap("tab-settings");
    run.tap("Community Settings");
    run.tap("Primary Language");
    assert_eq!(label(&run, "Primary Language"), "Primary Language, English");
    run.tap("de");
    assert_eq!(run.frame().route, "server.community");
    assert_eq!(label(&run, "Primary Language"), "Primary Language, Deutsch");
}

#[test]
fn sensitive_media_filters_are_chosen_one_by_one() {
    let mut run = start(None, "usual");
    run.simulator.visit("settings.social.filters");
    run.tick();
    run.tap("sensitive-gore-guilds");
    assert!(run.shows("Graphic Media"));
    assert!(!run.shows("\"accessibilityLabel\":\"Block, \""));
    run.tap("Show");
    assert_eq!(
        label(&run, "sensitive-gore-guilds"),
        "Messages in server channels, Show"
    );
    assert_eq!(
        label(&run, "sensitive-explicit-guilds"),
        "Messages in server channels, Blur"
    );
}

#[test]
fn a_channel_moves_to_another_category() {
    let mut run = server_settings("moderator");
    run.tap("tab-settings");
    run.tap("Channels");
    pressed_by(&mut run, "key", "server-channel:1580000000000001005");
    run.tap("Category");
    assert_eq!(run.frame().route, "server.channel.category");
    assert!(run.shows("Move from "));
    run.tap("Uncategorized");
    assert_eq!(run.frame().route, "server.channel");
    assert_eq!(label(&run, "Category"), "Category, Uncategorized");
}

#[test]
fn a_status_says_when_it_clears() {
    let mut run = start(None, "usual");
    run.simulator.visit("status");
    run.tick();
    run.tap("custom-status-clear-at-row");
    assert!(run.shows("24 hours (tomorrow at "));
    assert_eq!(
        run.frame()
            .tree
            .to_string()
            .matches("\"Set your status\"")
            .count(),
        1
    );
    run.tap("clear-after-2");
    run.tap("custom-status-duration-ok");
    let shown = label(&run, "custom-status-clear-at-row");
    assert!(shown.starts_with("Clear at, 1 hour ("), "{shown}");
}

#[test]
fn the_audit_log_names_the_chosen_action() {
    let mut run = server_settings("moderator");
    run.tap("tab-settings");
    run.tap("Audit Log");
    run.tap("audit-filters");
    run.tap("Filter by Action");
    run.tap("audit-filter-22");
    assert_eq!(run.frame().route, "server.audit");
    assert_eq!(
        label(&run, "audit-filters"),
        "Search Filters, All Users, Ban Member"
    );
}

#[test]
fn a_profile_is_edited_for_one_server() {
    let mut run = start(None, "usual");
    run.simulator.visit("profile.edit");
    run.tick();
    run.tap("profile-selector");
    run.tap("server");
    assert_eq!(run.frame().route, "profile.edit.server");
}

#[test]
fn a_person_is_blocked_from_the_profile_menu() {
    let mut run = start(None, "usual");
    let author = run.starting("message.avatar:");
    run.tap(&author);
    run.tap("Open User Action menu");
    assert_eq!(run.frame().route, "profile.menu");
    assert!(run.shows("Report User Profile"));
    assert!(!run.shows("Add App"));
    pressed_by(&mut run, "accessibilityLabel", "Block");
    assert_eq!(run.frame().route, "profile");
    assert!(
        run.simulator
            .server()
            .relationships
            .values()
            .any(|relationship| relationship["type"] == 2)
    );
}

#[test]
fn an_event_is_given_a_place() {
    let mut run = start(None, "usual");
    run.simulator.visit("events");
    run.tick();
    pressed_by(&mut run, "accessibilityLabel", "Create Event");
    assert_eq!(run.frame().route, "server.event");
    run.tap("Somewhere Else");
    assert_eq!(
        find_props(&run, "Somewhere Else", "accessibilityChecked"),
        true
    );
    run.tap("guild-event-where-close");
    assert_eq!(run.frame().route, "events");
}

#[test]
fn a_server_is_added_from_the_bar() {
    let mut run = start(None, "usual");
    run.simulator.visit("home");
    run.tick();
    run.tap("navigation.add_server");
    assert_eq!(run.frame().route, "servers.add");
    assert!(run.shows("navigation.messages"));
    assert!(run.shows("no theme required"));
    assert!(!run.shows("Join communities"));
    run.tap("navigation.messages");
    assert_ne!(run.frame().route, "servers.add");
}

#[test]
fn leaving_the_server_asks_first_like_discord() {
    let mut run = server_settings("moderator");
    run.tap("Leave Server");
    let asked = run
        .effects
        .iter()
        .rfind(|effect| effect["kind"] == "alert")
        .expect("an alert");
    assert_eq!(asked["buttons"], json!(["Cancel", "Leave Server"]));
    assert!(
        asked["title"]
            .as_str()
            .is_some_and(|title| title.starts_with("Leave '"))
    );
}

#[test]
fn a_linked_role_opens_the_apps_verification_page() {
    let mut run = start(None, "usual");
    run.simulator.visit("linked.roles");
    run.tick();
    let sponsor = run
        .node(|node| node["props"]["accessibilityLabel"] == "Sponsor")
        .expect("the Sponsor row");
    assert!(run.simulator.touch(&[sponsor], Touch::Tap));
    run.tick();
    assert!(run.effects.iter().any(|effect| {
        effect["kind"] == "open"
            && effect["url"]
                .as_str()
                .is_some_and(|url| url.ends_with("/linked-roles"))
    }));
}

#[test]
fn an_automod_rule_opens_its_recorded_page() {
    let mut run = start(None, "usual");
    run.simulator.visit("server.automod");
    run.tick();
    let spam = run
        .node(|node| {
            node["props"]["accessibilityId"]
                .as_str()
                .is_some_and(|id| id.starts_with("automod-3-"))
        })
        .expect("the spam rule");
    assert!(run.simulator.touch(&[spam], Touch::Tap));
    run.tick();
    assert_eq!(run.frame().route, "server.automod.spam");
}

#[test]
fn a_reorder_mode_opens_its_recorded_page() {
    let mut run = start(None, "usual");
    run.simulator.visit("server.channels.reorder");
    run.tick();
    let text = run
        .node(|node| node["props"]["accessibilityLabel"] == "Text Channels")
        .expect("the text channels row");
    assert!(run.simulator.touch(&[text], Touch::Tap));
    run.tick();
    assert_eq!(run.frame().route, "server.channels.reorder.text");
}

#[test]
fn a_reorder_row_offers_its_moves() {
    let mut run = start(None, "usual");
    run.simulator.visit("server.channels.reorder.categories");
    run.tick();

    let rows: Vec<i32> = {
        let mut found = Vec::new();
        visit(&run.frame().tree, &mut found);
        found
            .into_iter()
            .filter(|node| {
                run.frame()
                    .taps
                    .contains(&(node["id"].as_i64().unwrap_or(-1) as i32))
            })
            .filter(|node| {
                node["props"]["accessibilityLabel"]
                    .as_str()
                    .is_some_and(|name| !name.is_empty())
            })
            .filter_map(|node| i32::try_from(node["id"].as_i64()?).ok())
            .collect()
    };

    let first = *rows.first().expect("a reorder row");
    assert!(run.simulator.touch(&[first], Touch::Tap));
    run.tick();
    assert_eq!(run.frame().route, "choice");
    assert!(run.shows("Move down"));
}

#[test]
fn a_checkbox_row_ticks_and_unticks() {
    let mut run = start(None, "usual");
    run.simulator.visit("invite.roles");
    run.tick();
    let row = run.starting("invite-settings-role-");
    let ticked = "rn_ic_radio_square_checked_24px";
    assert!(!run.shows(ticked));

    run.tap(&row);
    assert!(run.shows(ticked));

    run.tap(&row);
    assert!(!run.shows(ticked));
}

#[test]
fn a_badge_tile_opens_its_detail_sheet() {
    let mut run = start(None, "usual");
    run.simulator.visit("badges.directory");
    run.tick();
    let tile = labelled(&run, "Gifting");

    assert!(run.simulator.touch(&[tile], Touch::Tap));
    run.tick();
    assert_eq!(run.frame().route, "badges.detail.gifting");
}

#[test]
fn removing_my_reaction_from_the_reactors_sheet_drops_it() {
    let mut run = start(None, "usual");
    say(&mut run, "look at this");
    hold(&mut run, "look at this");
    run.tap("message.actions.quick_reaction:unicode:1f389");
    let pill = labelled(&run, "🎉, 1 reactions, press to unreact");
    assert!(run.simulator.touch(&[pill], Touch::Hold));
    run.tick();
    let remove = labelled(&run, "Remove");

    assert!(run.simulator.touch(&[remove], Touch::Tap));
    run.tick();
    run.simulator.back();
    run.tick();
    assert!(!run.shows("press to unreact"));
}

#[test]
fn declared_permissions_the_addon_never_used_are_named() {
    let mut run = start(Some("astral.ai.available()\n"), "");

    for _ in 0..20 {
        run.tick();
        std::thread::sleep(Duration::from_millis(10));
    }

    let report = run
        .effects
        .iter()
        .rev()
        .find(|effect| effect["kind"] == "unusedPermissions")
        .expect("an unused permissions report");
    let probe = report["plugins"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|plugin| plugin["id"] == "studio.probe")
        .expect("the probe's report");
    let unused: Vec<&str> = probe["unused"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();

    assert!(!unused.contains(&"ai"));
    assert!(unused.contains(&"ui.clipboard"));
}

#[test]
fn a_drawn_png_reaches_the_studio_as_an_image() {
    let mut run = start(
        Some(
            "local drawn = canvas.new(2, 2)\ndrawn:fill(0x5865F2)\nastral.images.from_png(drawn:topng())\n",
        ),
        "",
    );

    for _ in 0..20 {
        run.tick();
        std::thread::sleep(Duration::from_millis(10));
    }

    let image = run
        .effects
        .iter()
        .find(|effect| effect["kind"] == "image")
        .expect("an image effect");

    assert!(
        image["name"]
            .as_str()
            .is_some_and(|name| name.starts_with("astral_image_"))
    );
    assert!(
        image["png"]
            .as_str()
            .is_some_and(|png| png.starts_with("iVBORw0KGgo"))
    );
}

#[test]
fn a_crawl_opens_every_screen_and_returns_to_where_it_began() {
    let mut run = start(None, "usual");
    let report = run.simulator.crawl(now_ms());
    let screens = report["screens"].as_array().expect("screens");
    let opened = screens
        .iter()
        .filter(|screen| screen["opened"] == true)
        .count();

    assert!(screens.len() > 100);
    assert!(
        opened * 2 > screens.len(),
        "{opened} of {} opened",
        screens.len()
    );
    assert_eq!(run.simulator.facts()["route"], "chat");
}

fn scrambled_in_the_chat(text: &str) -> Vec<Value> {
    let source = format!(
        r#"
astral.ui.insert("message-row", function()
    return {{ type = "text", text = {text} }}
end)
"#
    );
    let mut run = start(Some(&source), "usual");
    let report = run.simulator.crawl(now_ms());
    let chat = report["screens"]
        .as_array()
        .expect("screens")
        .iter()
        .find(|screen| screen["route"] == "chat")
        .expect("the chat")
        .clone();

    chat["scrambled"].as_array().cloned().unwrap_or_default()
}

#[test]
fn a_crawl_names_the_line_a_right_to_left_name_scrambles() {
    let found = scrambled_in_the_chat(r#""See " .. "Sol" .. " - 5 reviews""#);
    let first = found.first().expect("a scrambled line");

    assert_eq!(first["addon"], "studio.probe");
    assert_eq!(first["text"], "See Sol - 5 reviews");
    assert_eq!(first["shown"], "See דנה כהן - 5 reviews");
    assert_eq!(first["meant"], "See \u{2068}דנה כהן\u{2069} - 5 reviews");
    assert!(first["offset"].is_number());
}

#[test]
fn a_crawl_leaves_an_isolated_name_and_texts_without_names_alone() {
    assert_eq!(
        scrambled_in_the_chat(r#""See " .. astral.text.isolate("Sol") .. " - 5 reviews""#),
        [Value::Null; 0]
    );
    assert_eq!(
        scrambled_in_the_chat(r#""5 reviews and no name""#),
        [Value::Null; 0]
    );
}

#[test]
fn voice_calls_send_synthetic_frames_and_people_speak() {
    let source = r#"
astral.events.on(astral.Event.VoiceGatewaySend, function(frame)
    for _, codec in ipairs(frame.data.codecs) do
        if codec.name == "VP9" then
            codec.priority = 1
        end
    end
    return frame.data
end, { "1" })
astral.events.on(astral.Event.VoiceSpeaking, function(event)
    print("speaking", event.user_id, event.speaking)
end)
"#;
    let mut run = start(Some(source), "usual");
    let lounge = "1580000000000001004";
    assert!(run.simulator.facts()["voice"].is_string());

    run.simulator
        .act_as(&json!({ "kind": "voice", "user": ME, "voice": lounge, "stream": true }))
        .expect("joining the call");
    run.wait("the codec pick", |run| {
        run.effects.iter().any(|effect| {
            effect["line"].as_str().is_some_and(|line| {
                line.contains("(Go Live)") && line.ends_with("the server picked VP9")
            })
        })
    });

    run.simulator
        .act_as(&json!({ "kind": "voice", "user": SOL, "voice": lounge }))
        .expect("sol joins");
    run.simulator
        .act_as(&json!({ "kind": "speak", "user": SOL, "speaking": true }))
        .expect("sol speaks");
    run.wait("the speaking event", |run| {
        run.effects.iter().any(|effect| {
            effect["line"]
                .as_str()
                .is_some_and(|line| line.ends_with(&format!("speaking {SOL} true")))
        })
    });
}

#[test]
fn the_default_scene_offers_a_voice_channel_to_join() {
    let mut run = start(None, "");
    let voice = run.simulator.facts()["voice"]
        .as_str()
        .expect("a voice channel")
        .to_owned();

    run.simulator
        .act_as(&json!({ "kind": "voice", "user": SOL, "voice": voice }))
        .expect("sol joins voice");
    run.simulator
        .act_as(&json!({ "kind": "speak", "user": SOL, "speaking": true }))
        .expect("sol speaks");
}

#[test]
fn the_keyboard_lifts_the_composer_by_its_height() {
    let mut run = start(None, "usual");
    assert_eq!(
        find_props(&run, "keyboard-slot", "height").as_f64(),
        Some(0.0)
    );

    run.simulator.set_keyboard(336.0);
    run.tick();
    assert_eq!(find_props(&run, "keyboard-slot", "height"), json!(312.0));

    run.simulator.set_keyboard(0.0);
    run.tick();
    assert_eq!(
        find_props(&run, "keyboard-slot", "height").as_f64(),
        Some(0.0)
    );
}

#[test]
fn simulated_members_reach_an_addon_like_real_ones() {
    const SECOND_MS: f64 = 1000.0;
    let source = r#"
        astral.events.on("gateway", function(event)
            print("saw " .. event.type)
        end, { "GUILD_MEMBER_ADD", "TYPING_START", "MESSAGE_CREATE" })
    "#;
    let mut run = start(Some(source), "usual");
    run.simulator.gather(Some((7, Pace::Busy, false)));
    let begun = now_ms();
    let mut waits = Vec::new();

    for second in 1..=60 {
        let tick = run.simulator.tick(begun + f64::from(second) * SECOND_MS);
        waits.extend(tick.next);
    }

    let logs = ask(&mut run, "GET", "/logs", &json!({})).to_string();
    let seen = |event: &str| logs.find(&format!("saw {event}"));

    assert!(seen("GUILD_MEMBER_ADD").is_some(), "{logs}");
    assert!(seen("TYPING_START") < seen("MESSAGE_CREATE"), "{logs}");
    assert!(seen("TYPING_START").is_some(), "{logs}");
    assert!(
        waits.iter().all(|wait| *wait <= 10.0 * SECOND_MS),
        "{waits:?}"
    );

    run.simulator.gather(None);
    let quiet = ask(&mut run, "GET", "/logs", &json!({})).to_string();

    for second in 61..=120 {
        run.simulator.tick(begun + f64::from(second) * SECOND_MS);
    }

    let after = ask(&mut run, "GET", "/logs", &json!({})).to_string();
    assert_eq!(
        after.matches("saw ").count(),
        quiet.matches("saw ").count(),
        "{after}"
    );
}

#[test]
fn a_plugin_listens_to_any_view_event() {
    let mut run = start(
        Some(
            "astral.ui.on('message-row', 'longPress', fn(node, payload)\n\treturn node.type == 'view' and node.node > 0 and payload == nil\nend)\nlocal ended = astral.ui.on('message-row', 'press', fn() return true end)\nassert(astral.ui.off(ended) and not astral.ui.off(ended))\nastral.ui.on('message-row', 'drag', fn() end)\nassert(not pcall(astral.ui.on, 'composer', 'changeText', fn() end))\n",
        ),
        "usual",
    );

    let listens = |node: &Value| {
        node["props"]["accessibilityId"] == "message-row"
            && node["props"]["on"].to_string().contains("drag")
            && node["props"]["on"].to_string().contains("longPress")
    };

    run.wait("a listened row", |run| run.node(listens).is_some());
    let row = run.node(listens).expect("a row");

    let asked = |event: &str, run: &mut Run| {
        run.simulator
            .event(row, event, &astral_guest::Payload::Empty)
    };

    assert!(asked("longPress", &mut run));
    assert!(asked("drag", &mut run));
    assert!(!asked("press", &mut run));
}

fn choose_for(run: &mut Run, prefix: &str, picked: &str) {
    let row = run.starting(prefix);
    run.tap(&row);
    run.tap(picked);
}

#[test]
fn an_event_is_made_joined_and_canceled_on_the_phone() {
    let mut run = start(None, "moderator");
    run.simulator.visit("events");
    run.tick();
    pressed_by(&mut run, "accessibilityLabel", "Create Event");
    run.tap("Somewhere Else");
    run.tap("guild-event-where-next");

    for (name, text) in [
        ("Event Topic", "Game night"),
        ("Enter a location", "The park"),
    ] {
        let field = run
            .node(|node| node["kind"] == "input" && node["props"]["accessibilityLabel"] == name)
            .expect("a field");
        run.simulator.type_into(field, text);
        run.tick();
    }

    assert!(run.shows("What's your event about?") && !run.shows("Where is your event?"));
    run.tap("event-start-1440");
    run.tap("guild-event-details-next");
    assert_eq!(run.frame().route, "events");
    assert!(run.shows("Game night"));
    assert!(run.shows("1 person interested"));
    choose_for(&mut run, "listed-", "leave");
    assert!(run.shows("0 people interested"));
    choose_for(&mut run, "listed-", "delete");
    assert!(run.shows("There are no upcoming events."));
}

#[test]
fn an_addon_presses_what_a_finger_can() {
    let mut run = start(None, "moderator");

    let press = |run: &mut Run, identifier: &str| {
        let answer = run
            .simulator
            .phone()
            .dev(&json!({ "route": "/press", "method": "POST", "body": json!({ "identifier": identifier }).to_string() }));
        assert_eq!(answer["body"]["pressed"], true, "{identifier}");
        run.tick();
    };

    run.simulator.back();
    run.tick();
    press(&mut run, &format!("navigation.channel:{LOUNGE_VOICE}"));
    assert_eq!(run.frame().route, "voice");

    run.simulator.visit("events");
    run.tick();
    pressed_by(&mut run, "accessibilityLabel", "Create Event");
    run.tap("Voice Channel");
    press(&mut run, "guild-event-where-next");
    assert!(run.shows("What's your event about?"));
}

#[test]
fn server_pages_list_what_the_server_holds() {
    let mut run = start(None, "moderator");
    run.simulator.visit("server.integrations.webhooks");
    run.tick();
    run.tap("webhook-create");
    assert!(run.shows("Captain Hook"));
    run.simulator.visit("server.audit");
    run.tick();
    assert!(run.shows("created a webhook"));
    run.simulator.visit("server.emoji");
    run.tick();
    run.tap("Upload Emoji");
    let asked = run
        .effects
        .iter()
        .find(|effect| effect["kind"] == "pickFile")
        .cloned()
        .expect("a file question");
    run.simulator.complete(&json!({
        "kind": "pickFile", "request": asked["request"], "name": "party blob.png", "data": "iVBORw0KGgo=",
    }));
    run.tick();
    assert!(run.shows(":party_blob:"));
    assert!(run.shows("data:image/png;base64,iVBORw0KGgo="));
    choose_for(&mut run, "listed-", "delete");
    assert!(!run.shows(":party_blob:"));
}

#[test]
fn the_plus_button_offers_photos_to_send() {
    let mut run = start_with(None, &["picker-video-previews"], "usual");
    run.tap("composer.attachments");
    assert!(run.shows("picked://p1"));
    assert!(run.shows("0:48"));
    run.tap("media-tile-1");
    run.tap("draft-sheet-remove-1");
    run.tap("media-tile-2");
    assert!(!run.shows("picked://p1") && run.shows("picked://p2"));
    run.wait("the video's download", |run| run.shows("Downloading"));
    run.wait("the video", |run| run.shows("/astral-picked/"));
    run.tap("draft-sheet-send");
    assert_eq!(run.frame().route, "chat");
    run.wait("the video", |run| run.shows("studio-clip.mp4"));
    run.tap("composer.attachments");
    run.simulator.back();
    run.tick();
    assert!(!run.shows("picked://p1"));
}

#[test]
fn a_busy_phone_draws_without_addons_and_catches_up() {
    let mut run = start(
        Some(
            "astral.ui.insert('message-row', |context| -> { type = 'text', text = 'seen ' .. context.message_id })",
        ),
        "usual",
    );
    run.wait("the addon", |run| run.shows("seen "));
    let rows = |run: &Run| run.frame().tree.to_string().matches("seen ").count();
    let before = rows(&run);
    assert!(run.simulator.happen(Input::Busy { on: true }));
    run.effects.clear();
    run.write("Hello there");
    run.tap("send");
    run.wait("a drawing without the addon", |run| {
        run.effects.iter().any(|effect| {
            effect["kind"] == "simulated"
                && effect["line"]
                    .as_str()
                    .is_some_and(|line| line.contains("inserts ×"))
        })
    });
    run.wait("the addon again", |run| rows(run) > before);
}

const REMEMBERS_ACCOUNTS: &str = r#"
astral.events.on(astral.Event.AccountSwitch, fn(event)
	astral.storage.set("from", event.previous_user_id)
	astral.storage.set("to", event.user_id)
	astral.storage.set("seen there", astral.storage.account.get("seen") or 0)
end)
"#;

#[test]
fn accounts_on_the_phone_keep_their_own_things() {
    let mut run = start(Some(REMEMBERS_ACCOUNTS), "usual");

    let stored = |run: &mut Run, key: &str| {
        ask(
            run,
            "POST",
            "/eval",
            &json!({ "plugin": "studio.probe", "code": format!("return astral.storage.get('{key}')") }),
        )
        .to_string()
    };

    let directs = |run: &Run| run.simulator.server().private_channels().len();
    ask(
        &mut run,
        "POST",
        "/eval",
        &json!({ "plugin": "studio.probe", "code": "astral.storage.account.set('seen', 1)" }),
    );
    let first = directs(&run);
    assert!(first > 0);

    assert!(run.simulator.happen(Input::Account { second: true }));
    run.tick();
    let second = run.simulator.server().me.clone();
    assert_ne!(second, ME);
    assert_eq!(run.simulator.client().me, second);
    assert_eq!(directs(&run), 0);
    assert!(
        run.simulator
            .server()
            .guilds
            .values()
            .all(|guild| { guild.members.contains_key(ME) && guild.members.contains_key(&second) })
    );
    assert!(stored(&mut run, "from").contains(ME));
    assert!(stored(&mut run, "to").contains(&second));
    assert!(stored(&mut run, "seen there").contains('0'));

    run.simulator.happen(Input::Account { second: false });
    run.tick();
    assert_eq!(run.simulator.server().me, ME);
    assert_eq!(directs(&run), first);
    assert!(stored(&mut run, "seen there").contains('1'));
}

fn chat_list(run: &mut Run) -> Value {
    let frame = run.frame().tree.clone();
    let mut found = Vec::new();
    visit(&frame, &mut found);

    found
        .into_iter()
        .find(|node| {
            node["kind"] == "list"
                && node["children"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|row| row["props"]["accessibilityId"] == "message-row")
        })
        .cloned()
        .expect("a chat")
}

fn row_of(list: &Value, text: &str) -> Option<Value> {
    list["children"]
        .as_array()?
        .iter()
        .find(|row| row.to_string().contains(&format!("\"text\":\"{text}\"")))
        .cloned()
}

fn key_of(row: &Value) -> Option<String> {
    row["props"]["key"].as_str().map(str::to_owned)
}

fn row_key(list: &Value, text: &str) -> Option<String> {
    key_of(&row_of(list, text)?)
}

fn scroll_between(run: &mut Run, top: Option<String>, bottom: Option<String>) -> Value {
    run.simulator.happen(Input::Scrolled {
        away: true,
        past_new: false,
        top,
        bottom,
    });
    run.tick();

    chat_list(run)
}

#[test]
fn a_long_chat_holds_only_the_rows_around_what_is_in_view() {
    const SENT: usize = 60;
    const HELD: usize = 24;

    let mut run = start(None, "usual");
    run.simulator.lift_rate_limits();

    for number in 0..SENT {
        run.simulator.say(&format!("line {number}"));
        run.tick();
    }

    run.wait("the last line", |run| run.shows("line 59"));

    let newest = chat_list(&mut run);
    let total = newest["props"]["count"].as_u64().expect("a count");
    assert_eq!(newest["children"].as_array().map(Vec::len), Some(HELD));
    assert_eq!(newest["props"]["first"], total - HELD as u64);
    assert!(row_of(&newest, "line 10").is_none());

    let kept = row_of(&newest, "line 40").expect("a row");
    let scrolled = scroll_between(
        &mut run,
        row_key(&newest, "line 38"),
        row_key(&newest, "line 42"),
    );
    assert_eq!(scrolled["props"]["count"], total);
    assert!(row_of(&scrolled, "line 28").is_some());
    assert!(row_of(&scrolled, "line 52").is_some());
    assert!(row_of(&scrolled, "line 10").is_none());
    assert_eq!(
        row_of(&scrolled, "line 40").expect("a row")["id"],
        kept["id"]
    );

    run.settle_at(now_ms());
    let scrolled = chat_list(&mut run);
    let drawn = run.frames.len();
    let nearby = scroll_between(
        &mut run,
        row_key(&scrolled, "line 32"),
        row_key(&scrolled, "line 36"),
    );
    assert_eq!(run.frames.len(), drawn);
    assert_eq!(nearby, scrolled);

    let further = scroll_between(
        &mut run,
        key_of(&scrolled["children"][0]),
        key_of(&scrolled["children"][4]),
    );
    assert_ne!(further["props"]["first"], scrolled["props"]["first"]);
    assert!(row_of(&further, "line 18").is_some());
    assert!(row_of(&further, "line 59").is_none());
}

fn press(run: &mut Run, label: &str) {
    let mut above = Vec::new();
    run.wait(label, |run| run.shows(label));
    assert!(path_to(&run.frame().tree, label, &mut above), "no {label}");
    above.reverse();
    assert!(run.simulator.touch(&above, Touch::Tap), "{label} is dead");
    run.tick();
}

fn path_to(node: &Value, wanted: &str, above: &mut Vec<i32>) -> bool {
    above.push(i32::try_from(node["id"].as_i64().unwrap_or_default()).unwrap_or_default());

    let is_found = node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|child| path_to(child, wanted, above))
        || node["props"]
            .as_object()
            .is_some_and(|props| props.values().any(|value| value == wanted));

    if !is_found {
        above.pop();
    }

    is_found
}

fn posted(run: &Run, content: &str) -> bool {
    run.simulator.server().messages[run.simulator.channel()]
        .values()
        .any(|message| message["content"] == content)
}

#[test]
fn a_held_message_waits_in_the_chat_and_comes_back_when_it_is_undone() {
    let mut run = start_with(None, &["undo-send"], "usual");
    run.wait("the addon", |_| {
        astral_core::lua::host::plugins_json()[0]["running"] == true
    });
    run.write("too early");
    run.tap("send");
    run.wait("the countdown", |run| run.shows("Sending in 4 s"));
    assert_eq!(run.unsent("too early"), Some(Some(Unsent::Sending)));
    assert!(!posted(&run, "too early"));

    press(&mut run, "Undo");
    run.wait("the text", |_| {
        astral_core::lua::host::eval("astral.undo-send", "return astral.ui.composer_text()")
            == "too early"
    });
    run.wait("the end of the row", |run| {
        run.unsent("too early").is_none()
    });
    assert!(!posted(&run, "too early"));
}

const HOLDER: &str = r#"
astral.net.intercept({ method = "POST", path = "/messages$", request = fn(request)
    if not request.body:find("wait", 1, true) then
        return nil
    end
    astral.discord.request({ path = "/users/@me" }, fn(answer)
        astral.net.release(request.id, { body = request.body:gsub("wait", tostring(answer.status)) })
    end)
    return astral.net.HOLD
end })
astral.net.intercept({ method = "POST", path = "/messages$", request = fn(request)
    return { body = (request.body:gsub("cat", "dog")) }
end })
astral.ui.copy("ready")
"#;

#[test]
fn an_answer_from_discord_lets_a_held_message_go_on_to_the_next_hook() {
    let mut run = start(Some(HOLDER), "usual");
    run.wait("the addon", |run| {
        run.effects
            .contains(&json!({ "kind": "clipboard", "text": "ready" }))
    });
    run.write("wait cat");
    run.tap("send");
    run.write("newer text");
    run.wait("the message", |run| posted(run, "200 dog"));
    run.wait("the end of the row", |run| run.unsent("wait cat").is_none());
    assert!(run.shows("newer text"), "the next draft is kept");
}

const REQUEST_COUNTER: &str = r#"
astral.net.intercept({ path = "/", request = fn(request)
    print("asked " .. request.method .. " " .. request.path)
    return nil
end })
astral.ui.copy("ready")
"#;

fn asked(run: &mut Run, method: &str, ending: &str) -> usize {
    let logs = ask(run, "GET", "/logs", &Value::Null).to_string();

    logs.split(&format!("asked {method} "))
        .skip(1)
        .filter(|rest| {
            rest.split(['"', ' ', '\\'])
                .next()
                .is_some_and(|path| path.ends_with(ending))
        })
        .count()
}

/// How often it was asked, once that is as often as `wanted` or it is clear that no more comes.
fn asked_by_now(run: &mut Run, method: &str, ending: &str, wanted: usize) -> usize {
    let deadline = Instant::now() + WAIT;

    while asked(run, method, ending) < wanted && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
        run.tick();
    }

    run.tick();
    asked(run, method, ending)
}

fn reopen(run: &mut Run, channel: &str) {
    reopen_at(run, channel, now_ms());
}

fn reopen_at(run: &mut Run, channel: &str, now_ms: f64) {
    run.simulator
        .go_to(&format!("channel server {channel}"))
        .expect("the channel");
    run.tick_at(now_ms);
}

fn sign_in_again(run: &mut Run) {
    sign_in_again_at(run, now_ms());
}

fn sign_in_again_at(run: &mut Run, now_ms: f64) {
    for second in [true, false] {
        run.simulator.happen(Input::Account { second });
        run.tick_at(now_ms);
    }
}

fn is_ready(run: &mut Run) {
    run.wait("the addon", |run| {
        run.effects.iter().any(|effect| effect["text"] == "ready")
    });
}

#[test]
fn a_chat_its_pins_and_a_profile_are_each_asked_for_once() {
    let mut run = start(Some(REQUEST_COUNTER), "usual");
    is_ready(&mut run);
    let channel = run.simulator.channel().to_owned();
    let page = format!("/channels/{channel}/messages");
    let before = asked(&mut run, "GET", &page);
    reopen(&mut run, &channel);
    assert_eq!(asked_by_now(&mut run, "GET", &page, before + 1), before + 1);

    write_as_someone(&mut run, "hello from Sol");
    run.wait("the message", |run| run.shows("hello from Sol"));
    let (_, message) = run.row("hello from Sol");
    run.tap(&format!("message.avatar:{message}"));
    let profile = format!("/users/{SOL}/profile");
    assert_eq!(asked_by_now(&mut run, "GET", &profile, 1), 1);

    reopen(&mut run, &channel);
    run.simulator.open("members");
    run.tick();
    assert_eq!(asked_by_now(&mut run, "GET", "/messages/pins", 1), 1);

    run.simulator.open("search");
    run.tick();
    assert_eq!(
        asked_by_now(&mut run, "POST", "/messages/search/tabs", 2),
        2
    );
}

#[test]
fn the_app_knows_no_messages_until_it_opens_their_chat() {
    let mut run = start(None, "usual");
    let opened = run.simulator.channel().to_owned();
    let unopened: Vec<String> = run
        .simulator
        .server()
        .messages
        .iter()
        .filter(|(channel, messages)| {
            **channel != opened
                && !messages.is_empty()
                && run
                    .simulator
                    .server()
                    .channels
                    .get(*channel)
                    .is_some_and(|channel| channel["type"] == 0)
        })
        .map(|(channel, _)| channel.clone())
        .collect();
    let channel = unopened.first().expect("another chat with messages");
    assert!(!run.simulator.client().messages.contains_key(channel));

    reopen(&mut run, channel);
    run.wait("the messages", |run| {
        run.simulator
            .client()
            .messages
            .get(channel)
            .map(BTreeMap::len)
            == Some(run.simulator.server().messages[channel].len())
    });
}

#[test]
fn a_slow_connection_shows_rows_in_the_place_of_messages_on_their_way() {
    let mut run = start(None, "usual");
    write_as_someone(&mut run, "worth the wait");
    let channel = run.simulator.channel().to_owned();
    run.simulator.set_network(Network::Edge);
    let asked_at = now_ms();
    sign_in_again_at(&mut run, asked_at);
    reopen_at(&mut run, &channel, asked_at);
    assert!(run.shows("loading-0"));
    assert!(!run.shows("worth the wait"));

    run.wait("the messages", |run| run.shows("worth the wait"));
    assert!(!run.shows("loading-0"));
}

#[test]
fn older_messages_are_asked_for_when_the_oldest_ones_come_into_view() {
    const SENT: usize = 130;
    const PAGE: usize = 50;

    let mut run = start(None, "usual");
    run.simulator.lift_rate_limits();
    let channel = run.simulator.channel().to_owned();

    for number in 0..SENT {
        write_as_someone(&mut run, &format!("line {number}"));
    }

    run.tick();
    sign_in_again(&mut run);
    reopen(&mut run, &channel);
    let known = |run: &Run| run.simulator.client().messages[&channel].len();
    run.wait("the newest messages", |run| known(run) == PAGE);

    let newest = chat_list(&mut run);
    let (top, bottom) = (row_key(&newest, "line 125"), row_key(&newest, "line 129"));
    scroll_between(&mut run, top, bottom);
    assert_eq!(known(&run), PAGE);

    let oldest: Vec<String> = run.simulator.client().messages[&channel]
        .keys()
        .take(4)
        .map(u64::to_string)
        .collect();
    scroll_between(&mut run, oldest.first().cloned(), oldest.last().cloned());
    run.wait("the older messages", |run| known(run) == 2 * PAGE);
}

#[test]
fn message_logger_puts_a_deleted_message_back_after_reopening_the_chat() {
    let mut run = start_with(None, &["message-logger"], "usual");
    let channel = run.simulator.channel().to_owned();

    for _ in 0..50 {
        run.tick();
        std::thread::sleep(Duration::from_millis(10));
    }

    write_as_someone(&mut run, "I never said this");
    run.wait("the message", |run| run.shows("I never said this"));
    let message = run.simulator.server().messages[&channel]
        .values()
        .next_back()
        .and_then(|message| message["id"].as_str())
        .expect("an id")
        .to_owned();
    run.simulator
        .act_as(&json!({ "user": SOL, "kind": "delete", "message": message }))
        .expect("it was deleted");
    run.tick();
    assert!(run.simulator.server().message(&channel, &message).is_none());

    reopen(&mut run, &channel);
    run.wait("the kept message", |run| run.shows("I never said this"));
}

const REDRAWING: &str = r#"
astral.events.on("gateway", fn(event)
	astral.ui.refresh()
	astral.ui.refresh()
end, { astral.DispatchType.TypingStart })
"#;

#[test]
fn a_redraw_names_the_call_that_asked_for_it() {
    let mut run = start(None, "");
    ask(&mut run, "POST", "/activity", &json!({ "record": true }));
    ask(
        &mut run,
        "PUT",
        "/plugin",
        &json!({ "manifest": MANIFEST, "main": REDRAWING }),
    );
    run.tick();
    run.tick();
    ask(&mut run, "POST", "/activity", &json!({ "clear": true }));

    for sequence in 5..8 {
        run.simulator.gateway(json!({
            "op": 0, "s": sequence, "t": "TYPING_START",
            "d": { "user_id": SOL, "channel_id": "1300000000000000201" },
        }));
        run.tick();
    }

    let report = ask(&mut run, "POST", "/activity", &json!({}));
    let entries = report["entries"].as_array().expect("entries");
    let of = |kind: &str| {
        entries
            .iter()
            .filter(|entry| entry["kind"] == kind)
            .collect::<Vec<_>>()
    };
    let redraws: Vec<_> = of("redraw")
        .into_iter()
        .filter(|entry| entry["from"] != 0)
        .collect();
    assert_eq!(redraws.len(), 3, "{entries:#?}");

    for redraw in redraws {
        assert_eq!(redraw["whole"], true);
        assert_eq!(redraw["asked"], 2, "both calls end in one redraw");
        assert!(redraw["parts"].as_u64().is_some_and(|parts| parts > 0));
        let calls = of("call");
        let cause = calls
            .iter()
            .find(|call| call["id"] == redraw["from"])
            .expect("the call");
        assert_eq!(cause["path"], "ui.refresh");
        assert_eq!(cause["plugin"], redraw["plugin"]);
        assert!(
            cause["line"]
                .as_str()
                .is_some_and(|line| line.ends_with(":3"))
        );
    }
}

const COUNTING: &str = r#"
astral.state.count = 1
astral.on_reload = fn(state)
	state.count += 1
end
astral.ui.insert("message.", fn()
	return { type = astral.InsertNodeType.Text, text = "works " .. astral.state.count }
end)
"#;

#[test]
fn a_push_that_does_not_start_leaves_the_working_version_running() {
    let mut run = start(None, "");
    let mut push = |main: &str| {
        let reply = ask(
            &mut run,
            "PUT",
            "/plugin",
            &json!({ "manifest": MANIFEST, "main": main }),
        );
        run.tick();
        reply
    };

    let first = push("local = ");
    assert_eq!(first["running"], false);
    assert_eq!(first["kept"], false, "nothing worked before");
    assert_eq!(push(COUNTING)["running"], true);

    for (broken, problem) in [
        ("local = ", "studio.probe:1"),
        ("error('not today')", "not today"),
    ] {
        let reply = push(broken);
        assert_eq!(reply["running"], false, "{reply}");
        assert_eq!(reply["kept"], true, "{reply}");
        assert!(
            reply["error"]
                .as_str()
                .is_some_and(|text| text.contains(problem)),
            "{reply}"
        );
    }

    let status = ask(&mut run, "GET", "/status", &json!({}));
    let probe = status["plugins"]
        .as_array()
        .expect("plugins")
        .iter()
        .find(|plugin| plugin["id"] == "studio.probe")
        .expect("the probe")
        .clone();
    assert_eq!(probe["running"], true, "{probe}");
    assert_eq!(probe["error"].as_str().unwrap_or_default(), "", "{probe}");
    run.wait("the old version's text", |run| run.shows("works 3"));
}
