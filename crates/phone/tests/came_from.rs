use std::path::PathBuf;

use astral_core::lua::host;
use astral_core::network::http_answer;
use astral_phone::came_from::{Done, Question, Source, Trail};
use astral_phone::{Setup, Simulator};
use serde_json::{Value, json};

const PLUGIN: &str = "studio.words";
const NOW_MS: f64 = 1_790_000_000_000.0;
const ADDRESS: &str = "https://api.example.com/people";
const DRAW: &str = "local shown = nil\nlocal fn draw(text) shown = text astral.ui.refresh() end\nastral.ui.insert({ id = 'message.content:' }, fn() return shown and { type = 'text', text = shown } end)\n";

fn never_answers(options: &Value) -> Option<Value> {
    if options["url"] == ADDRESS {
        loop {
            std::thread::park();
        }
    }

    None
}

fn add_screen(simulator: &mut Simulator, name: &str) {
    let path = format!(
        "{}/../../apps/web/public/screens/{name}.bin",
        env!("CARGO_MANIFEST_DIR")
    );
    simulator
        .add_screen(name, &std::fs::read(path).expect("a capture"))
        .expect("a screen");
}

struct Probe {
    simulator: Simulator,
    root: PathBuf,
    now_ms: f64,
}

impl Probe {
    fn start(name: &str, source: &str) -> Self {
        let root = std::env::temp_dir().join(format!("astral-words-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("plugins").join(PLUGIN);
        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(
            root.join("settings.toml"),
            "[astral]\ndeveloper-mode = true\n",
        )
        .expect("settings");
        std::fs::write(
            folder.join("manifest.toml"),
            format!(
                "schema = 1\nid = \"{PLUGIN}\"\nname = \"Words\"\nversion = \"1.0.0\"\ndescription = \"Shows words.\"\nmain = \"main.lua\"\npermissions = [\"events.gateway\", \"network\", \"storage\", \"ui.insert\"]\nnetwork_hosts = [\"api.example.com\"]\n\n[[authors]]\nname = \"adrian\"\nid = \"224617799434108928\"\n"
            ),
        )
        .expect("a manifest");
        std::fs::write(folder.join("main.lua"), format!("{DRAW}{source}")).expect("a plugin");
        let setup: Setup = serde_json::from_value(json!({
            "root": root.to_string_lossy(), "version": "9.0.0", "now_ms": NOW_MS, "scene": "lounge", "follow_text": true,
        }))
        .expect("a setup");
        let mut simulator = Simulator::start(setup, |_| Value::Null).expect("a phone");
        http_answer::stand_in_with(never_answers);
        simulator.keep_journal(true);
        add_screen(&mut simulator, "flow");
        simulator.boot();

        let mut probe = Self {
            simulator,
            root,
            now_ms: NOW_MS,
        };

        probe.settle();

        probe
    }

    fn settle(&mut self) {
        for _ in 0..6 {
            self.now_ms += 50.0;
            let tick = self.simulator.tick(self.now_ms);

            for load in tick
                .effects
                .iter()
                .filter(|effect| effect["kind"] == "load")
            {
                add_screen(
                    &mut self.simulator,
                    load["name"].as_str().expect("a capture's name"),
                );
            }
        }
    }

    fn event(&mut self, data: Value) {
        self.simulator
            .gateway(json!({ "op": 0, "t": "TYPING_START", "d": data }));
        self.settle();
    }

    fn eval(&mut self, code: &str) {
        assert_eq!(host::eval(PLUGIN, code), "");
        self.settle();
    }

    fn answer(&mut self, body: &str) {
        let request = host::eval(PLUGIN, "return astral.state.asked")
            .parse()
            .expect("a request");
        host::complete_network_request(
            request,
            &json!({ "ok": true, "status": 200, "headers": {}, "body": body }),
        );
        self.settle();
    }

    fn shown(&mut self, word: &str) -> (i64, String) {
        fn find(node: &Value, word: &str) -> Option<(i64, String)> {
            let own = node["props"]["text"]
                .as_str()
                .filter(|text| !text.is_empty() && text.contains(word))
                .and_then(|text| Some((node["id"].as_i64()?, text.to_owned())));

            own.or_else(|| {
                node["children"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find_map(|child| find(child, word))
            })
        }

        let tree = self.simulator.phone().tree().expect("a screen");

        find(&tree, word).unwrap_or_else(|| panic!("{word} is not shown"))
    }

    fn follow(&mut self, word: &str) -> Trail {
        let (node, text) = self.shown(word);
        let before = text[..text.find(word).expect("the word")].to_owned();

        self.simulator
            .came_from(&Question::Shown {
                node,
                text,
                before,
                word: word.to_owned(),
            })
            .expect("a trail")
    }

    fn last_moment(&mut self) -> Option<u64> {
        self.simulator
            .journal()
            .moments()
            .filter(|moment| matches!(moment.cause, astral_phone::Cause::Gateway { .. }))
            .last()
            .map(|moment| moment.id)
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

const ON_TYPING: &str =
    "astral.events.on(astral.Event.Gateway, fn(event)\n\tlocal data = event.data\n";

fn on_typing(work: &str) -> String {
    format!("{ON_TYPING}\t{work}\nend, {{ 'TYPING_START' }})\n")
}

fn event_field(field: &str, moment: Option<u64>) -> Source {
    assert!(moment.is_some());

    Source::Event {
        name: "TYPING_START".to_owned(),
        field: Some(field.to_owned()),
        moment,
    }
}

fn setting(key: &str) -> Source {
    Source::Setting {
        key: key.to_owned(),
    }
}

fn storage(key: &str) -> Source {
    Source::Storage {
        key: key.to_owned(),
    }
}

fn lines(trail: &Trail) -> Vec<i32> {
    trail
        .links
        .iter()
        .filter_map(|link| link.line.as_ref())
        .map(|line| line.line)
        .collect()
}

#[test]
fn planted_1_an_event_field_that_was_replaced_and_joined() {
    let mut probe = Probe::start(
        "one",
        &on_typing("local name = data.nick:gsub('%s+', '_')\n\tdraw('typing: ' .. name)"),
    );
    probe.event(json!({ "channel_id": "5", "nick": "Planted  one" }));
    let trail = probe.follow("Planted");
    assert_eq!(trail.source, event_field("nick", probe.last_moment()));
    assert_eq!(lines(&trail), [7, 6]);
    assert!(matches!(&trail.links[0].done, Done::Shown { addon, .. } if addon == PLUGIN));
    assert_eq!(trail.links[1].done, Done::Joined);
    assert!(matches!(&trail.links[2].done, Done::Called { name, .. } if name == "gsub"));
}

const FORMATTED: &str =
    "draw(string.format('%s %s!', astral.settings.get('prefix', 'none'), data.member.name))";

#[test]
fn planted_2_a_nested_event_field_in_a_format() {
    let mut probe = Probe::start("two", &on_typing(FORMATTED));
    probe.eval("astral.settings.set('prefix', 'Wrongprefix')");
    probe.event(json!({ "channel_id": "5", "member": { "name": "Plantedtwo" } }));
    let trail = probe.follow("Plantedtwo");
    assert_eq!(
        trail.source,
        event_field("member.name", probe.last_moment())
    );
    let beside = &trail.links[1].beside;
    assert_eq!(beside.len(), 1);
    assert_eq!(beside[0].source, setting("prefix"));
    let other = probe
        .simulator
        .came_from(&Question::Note {
            note: beside[0].note,
            word: beside[0].text.clone(),
        })
        .expect("a trail");
    assert_eq!(other.source, setting("prefix"));
}

#[test]
fn planted_3_a_setting_in_the_same_format() {
    let mut probe = Probe::start("three", &on_typing(FORMATTED));
    probe.eval("astral.settings.set('prefix', 'Wrongprefix')");
    probe.event(json!({ "channel_id": "5", "member": { "name": "Someone" } }));
    let trail = probe.follow("Wrongprefix");
    assert_eq!(trail.source, setting("prefix"));
    assert_eq!(trail.line.expect("a line").line, 6);
}

#[test]
fn planted_4_a_setting_in_a_list_that_is_joined() {
    let mut probe = Probe::start(
        "four",
        "astral.state.go = fn()\n\tlocal parts = { 'a', astral.settings.get('ending', ''):upper(), 'b' }\n\tdraw(table.concat(parts, ' '))\nend\n",
    );
    probe.eval("astral.settings.set('ending', 'plantedfour')");
    probe.eval("astral.state.go()");
    let trail = probe.follow("PLANTEDFOUR");
    assert_eq!(trail.source, setting("ending"));
    assert_eq!(trail.word, "plantedfour");
    assert_eq!(lines(&trail), [6, 5]);
}

#[test]
fn planted_5_a_field_of_a_saved_table() {
    let mut probe = Probe::start(
        "five",
        "astral.state.go = fn()\n\tlocal saved = astral.storage.get('people', {})\n\tdraw($'hello {saved[2].name}, welcome')\nend\n",
    );
    probe.eval("astral.storage.set('people', { { name = 'right' }, { name = 'Plantedfive' } })");
    probe.eval("astral.state.go()");
    let trail = probe.follow("Plantedfive");
    assert_eq!(trail.source, storage("people"));
    assert!(lines(&trail).contains(&6));
}

#[test]
fn planted_6_a_saved_text_rebuilt_letter_by_letter() {
    let mut probe = Probe::start(
        "six",
        "astral.state.go = fn()\n\tlocal saved = astral.storage.get('note', '')\n\tlocal built = ''\n\tfor at = 1, #saved do\n\t\tbuilt = built .. saved:sub(at, at)\n\tend\n\tdraw(built)\nend\n",
    );
    probe.eval("astral.storage.set('note', 'the Plantedsix text')");
    probe.eval("astral.state.go()");
    let trail = probe.follow("Plantedsix");
    assert_eq!(trail.source, storage("note"));
    assert!(trail.links.iter().any(|link| link.times > 3), "{trail:#?}");
    assert!(trail.links.len() < 6);
}

const ASK: &str = "astral.state.go = fn()\n\tastral.state.asked = astral.net.request({ url = 'https://api.example.com/people' }, fn(response)\n\t\t";

fn asking(work: &str) -> String {
    format!("{ASK}{work}\n\tend)\nend\n")
}

fn is_from_web(source: &Source) -> bool {
    matches!(source, Source::Web { address, moment, .. } if address == ADDRESS && moment.is_some())
}

#[test]
fn planted_7_a_field_of_a_web_answer() {
    let mut probe = Probe::start(
        "seven",
        &asking("draw('Reviewed by ' .. response.json.people[1].name)"),
    );
    probe.eval("astral.state.go()");
    probe.answer(r#"{"people":[{"name":"Plantedseven"}]}"#);
    let trail = probe.follow("Plantedseven");
    assert!(is_from_web(&trail.source), "{trail:#?}");
    assert!(
        trail.links.iter().any(|link| matches!(&link.done, Done::Called { field: Some(field), .. } if field == "people.1.name")),
        "{trail:#?}"
    );
}

#[test]
fn planted_8_a_part_of_a_web_answers_body() {
    let mut probe = Probe::start(
        "eight",
        &asking("draw(response.body:match('<b>(.-)</b>'):strip())"),
    );
    probe.eval("astral.state.go()");
    probe.answer("<p>no</p><b> Plantedeight </b>");
    let trail = probe.follow("Plantedeight");
    assert!(is_from_web(&trail.source), "{trail:#?}");
}

#[test]
fn planted_9_an_event_field_that_was_saved_and_read_again() {
    let mut probe = Probe::start(
        "nine",
        &on_typing(
            "astral.storage.set('last', { name = data.nick })\n\tdraw('last: ' .. astral.storage.get('last').name)",
        ),
    );
    probe.event(json!({ "channel_id": "5", "nick": "Plantednine" }));
    let trail = probe.follow("Plantednine");
    assert_eq!(trail.source, event_field("nick", probe.last_moment()));
    assert!(
        trail
            .links
            .iter()
            .any(|link| matches!(&link.done, Done::Kept { place } if *place == storage("last"))),
        "{trail:#?}"
    );
}

#[test]
fn planted_10_a_saved_text_beside_a_web_answer() {
    let mut probe = Probe::start(
        "ten",
        &asking(
            "local label = coroutine.wrap(fn(text) return text:upper() end)(astral.storage.get('label'))\n\t\tdraw(label .. ': ' .. response.json.name)",
        ),
    );
    probe.eval("astral.storage.set('label', 'plantedten')");
    probe.eval("astral.state.go()");
    probe.answer(r#"{"name":"Somebody"}"#);
    let trail = probe.follow("PLANTEDTEN");
    assert_eq!(trail.source, storage("label"));
    assert!(is_from_web(&probe.follow("Somebody").source));
}

#[test]
fn text_from_bytes_numbers_and_code_is_not_guessed() {
    let mut probe = Probe::start(
        "lost",
        &on_typing(
            "local bytes = string.char(data.nick:byte(1, -1))\n\tdraw($'typed {bytes} {data.count + 1} times')",
        ),
    );
    probe.event(json!({ "channel_id": "5", "nick": "Lostname", "count": 41 }));
    assert_eq!(probe.follow("Lostname").source, Source::Bytes);
    assert_eq!(probe.follow("42").source, Source::Number);
    assert_eq!(probe.follow("typed").source, Source::Code);
}

#[test]
fn text_no_addon_touched_is_discords() {
    let mut probe = Probe::start("discord", "");
    let (_, text) = probe.shown("");
    let word = text.split_whitespace().next().expect("a word").to_owned();
    let trail = probe.follow(&word);
    assert_eq!(trail.source, Source::Discord);
    assert!(trail.links.is_empty());
}

#[test]
fn the_latest_of_two_events_is_named() {
    let mut probe = Probe::start("two-events", &on_typing("draw('now ' .. data.nick)"));
    probe.event(json!({ "channel_id": "5", "nick": "Same" }));
    let first = probe.last_moment();
    probe.event(json!({ "channel_id": "6", "nick": "Same" }));
    let trail = probe.follow("Same");
    assert_ne!(first, probe.last_moment());
    assert_eq!(trail.source, event_field("nick", probe.last_moment()));
}
