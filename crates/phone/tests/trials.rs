use std::path::Path;

use astral_phone::hunt::effect::{Effect, Search, outlined};
use astral_phone::hunt::place::{Place, moved};
use astral_phone::judge::day::Way;
use astral_phone::judge::drafts::{Draft, Interruption, is_safe};
use astral_phone::judge::modes::Action;
use astral_phone::judge::old_information::Old;
use astral_phone::judge::trial::{Trial, Tried, Trying};
use astral_phone::{Simulator, hunt};
use serde_json::json;

use crate::fast_clock;
use crate::judge::{PLUGIN, phone_with};

const MOST_STEPS: usize = 2000;

fn add_screens(simulator: &mut Simulator) {
    for name in hunt::captures() {
        let bytes = std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../apps/web/public/screens")
                .join(format!("{name}.bin")),
        )
        .expect("a captured screen");
        simulator.add_screen(name, &bytes).expect("a screen");
    }
}

fn tried(name: &str, source: &str, trial: &Trial) -> Tried {
    let (mut simulator, root) = phone_with(name, source, &json!({}), fast_clock::answer);
    add_screens(&mut simulator);
    let mut trying = Trying::begin(&mut simulator, PLUGIN, trial).expect("a trial");

    for _ in 0..MOST_STEPS {
        if trying.report().is_done() {
            break;
        }

        trying.step(&mut simulator);
    }

    let _ = std::fs::remove_dir_all(root);
    let report = trying.report();
    assert!(report.is_done(), "the trial never ends");

    report
}

const FOUR_BUTTONS: &str = r#"
local working = false
local waiting = false

local fn send(path)
	astral.net.request({ method = "POST", url = $"https://example.com/{path}", body = "{}" }, fn()
		working = false
		waiting = false
		astral.ui.refresh()
	end)
end

local fn button(label)
	return { type = "text", text = label, action = label }
end

astral.ui.insert({ id = "message.content:" }, fn()
	return {
		button(working and "Working" or "Spinner"),
		button("Buzzer"),
		button("Quiet once"),
		button("Quiet twice"),
	}
end, fn(_, action)
	if action == "Spinner" then
		working = true
		astral.ui.refresh()
		send("spinner")
	elseif action == "Buzzer" then
		astral.ui.haptic("light")
		send("buzzer")
	elseif action == "Quiet once" then
		if waiting then return end
		waiting = true
		send("once")
	elseif action == "Quiet twice" then
		send("twice")
	end
end)
"#;

#[test]
fn only_a_tap_without_any_sign_is_dead_and_only_a_repeated_request_is_double() {
    let trial = Trial::DeadTaps {
        patience_ms: 1000.0,
    };

    let Tried::DeadTaps(taps) = tried("dead-taps", FOUR_BUTTONS, &trial) else {
        panic!("another trial");
    };

    assert!(taps.buttons >= 4, "{taps:?}");
    let mut found: Vec<_> = taps
        .found
        .iter()
        .map(|tap| (tap.sent[0].address.clone(), tap.repeated.len()))
        .collect();
    found.sort();
    found.dedup();

    assert_eq!(
        found,
        [
            ("https://example.com/once".to_owned(), 0),
            ("https://example.com/twice".to_owned(), 1),
        ]
    );
    assert!(taps.found.iter().all(|tap| tap.line.is_some()));
}

const QUIET_TYPING: &str = r#"
astral.settings.switch("hidden", "Hidden", false)
astral.settings.switch("shown", "Shown", true)

astral.net.intercept({
	method = "POST",
	path = "^/api/v%d+/channels/%d+/typing$",
	request = || -> astral.settings.get("hidden", false) and { status = 204 } or nil,
})

astral.ui.insert({ id = "message.content:" }, fn()
	if astral.settings.get("shown", true) then
		return { type = "text", text = astral.settings.get("hidden", false) and "Hidden" or "Seen" }
	end
end)
"#;

const COLOURS: &str = r#"
astral.settings.switch("red", "Red", false)

astral.ui.insert({ id = "message.content:" }, fn()
	return { type = "view", width = 8, height = 8, color = astral.settings.get("red", false) and 0xFFFF0000 or 0xFF00FF00 }
end)
"#;

#[test]
fn a_mode_nobody_can_see_is_found_only_where_its_sign_is_switched_off() {
    let Tried::Modes(modes) = tried("modes", QUIET_TYPING, &Trial::Modes) else {
        panic!("another trial");
    };

    assert_eq!(modes.found.len(), 1);
    let found = &modes.found[0];
    assert_eq!(found.key, "hidden");
    assert_eq!(found.with, Some(("shown".to_owned(), json!(false))));
    assert_eq!(found.action, Action::Type);
    assert_eq!((found.sent_usually.len(), found.sent.len()), (1, 0));
}

#[test]
fn a_setting_that_only_changes_the_screen_is_no_mode() {
    let Tried::Modes(modes) = tried("colours", COLOURS, &Trial::Modes) else {
        panic!("another trial");
    };

    assert_eq!((modes.tried, modes.found.len()), (1, 0));
}

const EDITS: &str = r#"
astral.settings.switch("space", "Space", false)

astral.events.on(astral.Event.MessageCreate, fn(message)
	if message.from_me then
		astral.discord.request({
			method = "PATCH",
			path = $"/channels/{message.channel_id}/messages/{message.message_id}",
			body = { content = "Said" },
		}, fn() end)
	end
end)
"#;

#[test]
fn a_new_message_with_another_number_is_no_mode() {
    let Tried::Modes(modes) = tried("edits", EDITS, &Trial::Modes) else {
        panic!("another trial");
    };

    assert_eq!((modes.tried, modes.found.len()), (1, 0));
}

const HOLDS: &str = r#"
astral.settings.switch("space", "Space", false)

astral.net.intercept({
	method = "POST",
	path = "^/api/v%d+/channels/%d+/messages$",
	request = || -> astral.net.HOLD,
})
"#;

#[test]
fn a_request_an_addon_never_lets_go_does_not_stop_the_search() {
    let Tried::Modes(modes) = tried("holds", HOLDS, &Trial::Modes) else {
        panic!("another trial");
    };

    assert_eq!((modes.tried, modes.found.len()), (1, 0));
}

const BUZZES: &str = r#"
astral.events.on(astral.Event.MessageCreate, fn(message)
	if message and not message.from_me then
		astral.ui.haptic("medium")
	end
end)
"#;

#[test]
fn a_day_counts_every_buzz_and_is_the_same_for_the_same_seed() {
    let live = |name: &str| {
        let Tried::Day(day) = tried(name, BUZZES, &Trial::Day { seed: 7 }) else {
            panic!("another trial");
        };

        day
    };

    let (first, second) = (live("day-one"), live("day-two"));

    assert!(first.messages > 100);
    assert_eq!(first.interruptions.len(), first.messages);
    assert!(first.interruptions.iter().all(|one| one.way == Way::Buzz
        && one.person.is_some()
        && one.line.as_deref() == Some("studio.judged:4")));
    assert_eq!(first.interruptions, second.interruptions);
}

const FORGETS: &str = r#"
local fn open()
	local sheet
	sheet = astral.ui.sheet({ title = "Note", items = {
		astral.ui.build.input("send", { placeholder = "Your note" }),
	} }, fn(action, value)
		if action == "send" then
			sheet:close()
			astral.net.request({ method = "POST", url = "https://example.com/note", body = value }, fn() end)
		end
	end)
end

astral.ui.insert({ id = "message.content:" }, fn()
	return { type = "text", text = "Write a note", action = "open" }
end, open)
"#;

const KEEPS: &str = r#"
local fn items()
	local draft = astral.storage.get("draft", "")
	return {
		draft ~= "" and astral.ui.build.text($"Not sent yet: {draft}") or nil,
		astral.ui.build.input("send", { placeholder = "Your note", change_action = "typed" }),
	}
end

local fn open()
	local shown = {}
	for _, item in pairs(items()) do
		shown[#shown + 1] = item
	end
	local sheet
	sheet = astral.ui.sheet({ title = "Note", items = shown }, fn(action, value)
		if action == "typed" then
			astral.storage.set("draft", value)
		elseif action == "send" then
			sheet:close()
			astral.net.request({ method = "POST", url = "https://example.com/note", body = value }, fn(response)
				if response.ok then
					astral.storage.remove("draft")
				end
			end)
		end
	end)
end

astral.ui.insert({ id = "message.content:" }, fn()
	return { type = "text", text = "Write a note", action = "open" }
end, open)
"#;

const IN_SETTINGS: &str = r#"
astral.settings.switch("on", "On", true)
astral.settings.button("write", "Write a rule", fn()
	astral.ui.sheet({ title = "Rule", items = {
		astral.ui.build.input("save", { placeholder = "Find this" }),
	} }, fn() end)
end)
"#;

#[test]
fn a_field_behind_a_button_in_the_settings_is_found() {
    let draft = drafts_of("in-settings", IN_SETTINGS);

    assert_eq!(draft.label, "Find this");
    assert!(!is_safe(&draft), "{:?}", draft.outcomes);
}

const NAMES: &str = r#"
local names = {}

local fn rename()
	astral.ui.sheet({ title = "Rename", items = {
		astral.ui.build.input("done", { placeholder = "New name" }),
	} }, fn() end)
end

local fn open()
	local items = {
		astral.ui.build.input("add", { placeholder = "Name", change_action = "typed" }),
		astral.ui.build.button("Rename", "rename"),
	}
	for _, name in ipairs(names) do
		items[#items + 1] = astral.ui.build.text(name)
	end
	astral.ui.sheet({ title = "Names", items = items }, fn(action, value)
		if action == "typed" then
			names = { value }
		elseif action == "rename" then
			rename()
		end
	end)
end

astral.ui.insert({ id = "message.content:" }, fn()
	return { type = "text", text = "Names", action = "open" }
end, open)
"#;

#[test]
fn what_was_typed_on_the_way_does_not_count_as_kept() {
    let Tried::Drafts(drafts) = tried("names", NAMES, &Trial::Drafts) else {
        panic!("another trial");
    };

    let renamed = drafts
        .found
        .iter()
        .find(|draft| draft.label == "New name")
        .expect("the second field");

    assert!(!is_safe(renamed), "{:?}", renamed.outcomes);
}

fn drafts_of(name: &str, source: &str) -> Draft {
    let Tried::Drafts(drafts) = tried(name, source, &Trial::Drafts) else {
        panic!("another trial");
    };

    assert_eq!(drafts.fields, 1, "{drafts:?}");
    drafts.found[0].clone()
}

#[test]
fn a_forgotten_draft_is_lost() {
    let lost: Vec<_> = drafts_of("forgets", FORGETS)
        .outcomes
        .iter()
        .filter(|outcome| outcome.kept == Some(false))
        .map(|outcome| outcome.interruption)
        .collect();

    assert_eq!(
        lost,
        [
            Interruption::Swiped,
            Interruption::Offline,
            Interruption::Restarted,
        ]
    );
}

#[test]
fn a_stored_draft_survives() {
    let kept = drafts_of("keeps", KEEPS);

    assert!(is_safe(&kept), "{:?}", kept.outcomes);
    assert!(kept.outcomes.iter().all(|outcome| outcome.kept.is_some()));
}

const COUNTER: &str = r#"
local count = 0

astral.events.on(astral.Event.MessageCreate, fn()
	count += 1
end)

astral.ui.insert({ id = "message.content:" }, fn()
	return { type = "text", text = $"{count} new" }
end)
"#;

const REFRESHED: &str = r#"
local count = 0

astral.events.on(astral.Event.MessageCreate, fn()
	count += 1
	astral.ui.refresh()
end)

astral.ui.insert({ id = "message.content:" }, fn()
	return { type = "text", text = $"{count} new" }
end)
"#;

const CHANGING: &str = r#"
local drawn = 0

astral.ui.insert({ id = "message.content:" }, fn()
	drawn += 1
	return { type = "text", text = ("x"):rep(drawn) }
end)
"#;

fn old_in(name: &str, source: &str) -> Vec<Old> {
    let Tried::OldInformation(tried) = tried(name, source, &Trial::OldInformation) else {
        panic!("another trial");
    };

    assert!(tried.tried > 0);
    tried.found
}

#[test]
fn a_missing_refresh_is_named_with_its_step_and_remedy() {
    let found = old_in("stale", COUNTER);
    assert_eq!(found.len(), 1, "{}", json!(found));
    assert!(!found[0].changes_each_time);
    assert!(found[0].remedy.is_some());
    assert!(found[0].offset.is_some());
}

#[test]
fn an_addon_that_refreshes_shows_nothing_old() {
    let found = old_in("fresh", REFRESHED);
    assert!(found.is_empty(), "{}", json!(found));
}

#[test]
fn a_callback_that_changes_something_is_told_apart() {
    let found = old_in("changing", CHANGING);
    assert_eq!(found.len(), 1, "{}", json!(found));
    assert!(found[0].changes_each_time);
}

const EFFECT_TRIES: usize = 60;
const ANOTHER_CHANNEL: &str = "channel 1575508337838006282 1580000000000001003";

const SHOWS_THE_FIRST: &str = r#"
local seen = false

astral.events.on(astral.Event.MessageCreate, fn()
	seen = true
	astral.ui.refresh()
end)

astral.ui.insert({ id = "message.content:" }, fn()
	return seen and { type = "text", text = "seen" } or nil
end)
"#;

const ONLY_LISTENS: &str = r#"
local heard = 0

astral.events.on(astral.Event.MessageCreate, fn()
	heard += 1
end)
"#;

const ADDS_TO_MENU: &str = r#"
astral.ui.message_action("Count words", fn() end)
"#;

fn effect_of(name: &str, source: &str) -> (Option<Effect>, usize) {
    let (mut simulator, root) = phone_with(name, source, &json!({}), fast_clock::answer);
    add_screens(&mut simulator);
    let mut search = Search::begin(&mut simulator, PLUGIN, 1).expect("a search");

    for _ in 0..EFFECT_TRIES {
        search.step(&mut simulator);
    }

    let found = search.report().found;
    search.end(&mut simulator);
    let nodes = found.as_ref().map_or(0, |effect| {
        simulator.go_to(ANOTHER_CHANNEL).expect("another channel");
        let attempt = moved(&effect.attempt, &effect.place, &Place::of(&simulator));
        assert_ne!(Place::of(&simulator), effect.place);
        hunt::prepare(&mut simulator, PLUGIN, &attempt);

        for deed in &attempt.deeds {
            hunt::act(&mut simulator, PLUGIN, deed);
        }

        hunt::finish(&mut simulator);
        simulator.tick(simulator.now_ms() + 1000.0);

        outlined(&mut simulator, PLUGIN, &effect.contrasts).len()
    });
    let _ = std::fs::remove_dir_all(root);

    (found, nodes)
}

#[test]
fn a_text_that_waits_for_a_message_is_found_and_outlined_in_another_channel() {
    let (found, nodes) = effect_of("waits", SHOWS_THE_FIRST);
    let found = found.expect("an effect");
    assert!(found.is_noticed(), "{}", json!(found));
    assert_eq!(found.attempt.deeds.len(), 1, "{}", json!(found));
    assert!(nodes > 0, "{}", json!(found));
}

#[test]
fn a_row_in_the_menu_of_a_message_is_found() {
    let (found, nodes) = effect_of("menu", ADDS_TO_MENU);
    let found = found.expect("an effect");
    assert_eq!(found.attempt.deeds.len(), 1, "{}", json!(found));
    assert_eq!(nodes, 1, "{}", json!(found));
}

#[test]
fn an_addon_that_only_listens_shows_nothing() {
    let (found, _) = effect_of("listens", ONLY_LISTENS);
    assert!(found.is_none(), "{}", json!(found));
}
