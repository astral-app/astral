use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use astral_phone::timeline;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::dev::STUDIO;
use crate::flags::Flags;
use crate::studio_phone::{Look, RunningPhone};

const DEFAULT_WAIT_SECONDS: u64 = 10;

/// How much longer a simulated phone may take, since it shares the computer with every other test.
const SIMULATED_PATIENCE: u64 = 4;

const OUTPUT: &str = "e2e-output";
const TEST_CHANNEL: &str = "test-channel";
const VOICE_CHANNEL: &str = "voice-channel";
const VOICE_CHANNEL_ROW: &str = "navigation.channel:765896162234073118";
const STUDIO_VOICE_ROW: &str = "navigation.channel:1580000000000001004";
const POSTER: &str = "astral.e2e-poster";
const POSTER_FOLDER: &str = "packages/e2e/plugins/poster";
const TEST_CHANNEL_ID: &str = "709062739581992971";
const TEST_CHANNEL_ROW: &str = "navigation.channel:709062739581992971";
const WAY_TO_LIST: [&str; 2] = ["nav.back", "navigation.server:709061970078335027"];

const WAY_TO_SETTINGS: [&str; 3] = [
    "you_tab_settings_button",
    "you_bar_profile_button",
    "nav.back",
];

const HOME_LISTS: [&str; 2] = ["id:navigation.channel:*", "id:dm-add-friends"];
const WALK_LIMIT: Duration = Duration::from_secs(40);
const SCREEN_CHANGE: Duration = Duration::from_millis(900);
const POLL_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    name: String,
    #[serde(default)]
    scene: String,
    #[serde(default)]
    steps: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    open: Option<String>,
    press: Option<String>,
    touch: Option<String>,
    hold: Option<String>,
    r#type: Option<String>,
    into: Option<String>,
    submit: Option<String>,
    slide: Option<String>,
    to: Option<f64>,
    back: Option<bool>,
    person: Option<Value>,
    receive: Option<String>,
    data: Option<String>,
    answer: Option<String>,
    #[expect(dead_code, reason = "the timeline plans the answer")]
    status: Option<u16>,
    #[expect(dead_code, reason = "the timeline plans the answer")]
    body: Option<String>,
    #[expect(dead_code, reason = "the timeline orders the steps")]
    at: Option<f64>,
    after: Option<u64>,
    wait: Option<String>,
    gone: Option<String>,
    seconds: Option<u64>,
    eval: Option<String>,
    push: Option<String>,
    plugin: Option<String>,
    expect: Option<String>,
    screenshot: Option<String>,
    pause: Option<f64>,
}

impl Step {
    pub fn run_in(&mut self, plugin: &str) {
        self.plugin.get_or_insert_with(|| plugin.to_owned());
    }

    pub fn settles(&self) -> bool {
        self.wait.is_some() || self.gone.is_some()
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Device {
    Vphone,
    Avd,
    Studio,
}

impl Device {
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "" | "vphone" | "ios" => Ok(Self::Vphone),
            "avd" | "android" => Ok(Self::Avd),
            STUDIO => Ok(Self::Studio),
            other => Err(format!("device is vphone, avd or studio, not {other}")),
        }
    }

    fn command(self) -> &'static str {
        match self {
            Self::Vphone => "vphone",
            Self::Avd => "avd",
            Self::Studio => STUDIO,
        }
    }
}

pub fn astral(device: Device, arguments: &[&str]) -> Result<String, String> {
    let binary = std::env::current_exe()
        .map_err(|error| format!("Failed to find the astral binary: {error}"))?;
    let mut command = Command::new(binary);
    command.args(arguments);

    match device {
        Device::Avd => command.env("DEVICE", "android"),
        Device::Studio => command.env("DEVICE", STUDIO),
        Device::Vphone => command.env_remove("DEVICE"),
    };

    let output = command
        .output()
        .map_err(|error| format!("Failed to run astral {}: {error}", arguments.join(" ")))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();

    if output.status.success() {
        return Ok(stdout);
    }

    Err(format!(
        "astral {} failed: {}{}",
        arguments.join(" "),
        stdout,
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}

pub fn matches(node: &Value, locator: &str) -> bool {
    let field = |key: &str, shown: &str| {
        node.get(key)
            .or_else(|| node.get("props")?.get(shown))
            .and_then(Value::as_str)
            .unwrap_or_default()
    };

    if let Some(identifier) = locator.strip_prefix("id:") {
        let own = field("identifier", "accessibilityId");

        return match identifier.strip_suffix('*') {
            Some(prefix) => own.starts_with(prefix),
            None => own == identifier,
        };
    }

    let text = locator.strip_prefix("text:").unwrap_or(locator);
    field("text", "text").contains(text) || field("label", "accessibilityLabel").contains(text)
}

pub fn page_has(page: &Value, locator: &str) -> bool {
    match page {
        Value::Object(fields) => {
            let field = |key: &str| fields.get(key).and_then(Value::as_str).unwrap_or_default();

            let matched = match locator.strip_prefix("id:") {
                Some(identifier) => match identifier.strip_suffix('*') {
                    Some(prefix) => field("key").starts_with(prefix),
                    None => field("key") == identifier,
                },
                None => {
                    let text = locator.strip_prefix("text:").unwrap_or(locator);
                    field("title").contains(text)
                        || field("subtitle").contains(text)
                        || field("detail").contains(text)
                }
            };

            matched || fields.values().any(|value| page_has(value, locator))
        }
        Value::Array(items) => items.iter().any(|item| page_has(item, locator)),
        _ => false,
    }
}

pub fn find(node: &Value, locator: &str) -> bool {
    matches(node, locator)
        || node
            .get("children")
            .and_then(Value::as_array)
            .is_some_and(|children| children.iter().any(|child| find(child, locator)))
}

fn shown_on_screen(device: Device, locator: &str) -> bool {
    astral(device, &["dev", "screen", "--json"])
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .is_some_and(|tree| find(&tree, locator))
}

fn on_screen(device: Device, locator: &str) -> bool {
    shown_on_screen(device, locator) || in_discord_tree(device, locator)
}

fn in_discord_tree(device: Device, locator: &str) -> bool {
    astral(device, &["dev", "tree", "--json"])
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .is_some_and(|tree| {
            find(&tree, locator) || tree.get("page").is_some_and(|page| page_has(page, locator))
        })
}

fn wait_until(device: Device, locator: &str, present: bool, seconds: u64) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(seconds);

    loop {
        if on_screen(device, locator) == present {
            return Ok(());
        }

        if Instant::now() >= deadline {
            let state = if present { "appear" } else { "go away" };
            return Err(format!("{locator} did not {state} within {seconds} s"));
        }

        std::thread::sleep(POLL_INTERVAL);
    }
}

fn tap_emulator(identifier: &str, after: &str) -> Result<bool, String> {
    let reply = astral(Device::Avd, &["dev", "find", identifier, "--after", after])?;
    let found: Value = serde_json::from_str(&reply)
        .map_err(|error| format!("Failed to read where {identifier} is: {error}"))?;

    let (Some(x), Some(y)) = (found["x"].as_f64(), found["y"].as_f64()) else {
        return Ok(false);
    };

    crate::adb::open("")?.shell(&format!("input tap {} {}", x as i64, y as i64))?;

    Ok(true)
}

fn press_by_name(device: Device, identifier: &str, after: &str) -> Result<bool, String> {
    let reply = astral(device, &["dev", "press", identifier, "--after", after])?;

    Ok(serde_json::from_str::<Value>(&reply)
        .ok()
        .and_then(|reply| reply.get("pressed").and_then(Value::as_bool))
        .unwrap_or(false))
}

fn shows_exactly(node: &Value, text: &str) -> bool {
    ["text", "label"].iter().any(|key| node[*key] == text)
        || ["text", "accessibilityLabel"]
            .iter()
            .any(|key| node["props"][*key] == text)
}

fn named_around<'a>(
    node: &'a Value,
    shows: &dyn Fn(&Value) -> bool,
    around: &'a str,
) -> Option<&'a str> {
    let own = node
        .get("identifier")
        .or_else(|| node.get("props")?.get("accessibilityId"))
        .and_then(Value::as_str)
        .filter(|own| !own.is_empty())
        .unwrap_or(around);

    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| named_around(child, shows, own))
        .or_else(|| (!own.is_empty() && shows(node)).then_some(own))
}

pub fn press_target(tree: &Value, target: &str) -> Option<String> {
    let Some(text) = target.strip_prefix("text:") else {
        return Some(target.to_owned());
    };

    named_around(tree, &|node| shows_exactly(node, text), "")
        .or_else(|| named_around(tree, &|node| matches(node, target), ""))
        .map(str::to_owned)
}

fn press(device: Device, target: &str, after: u64) -> Result<(), String> {
    let tree = if target.starts_with("text:") {
        let screen = astral(device, &["dev", "screen", "--json"])?;
        serde_json::from_str(&screen).map_err(|error| format!("the screen: {error}"))?
    } else {
        Value::Null
    };

    let identifier =
        &press_target(&tree, target).ok_or_else(|| format!("nothing to press shows {target}"))?;
    let after = after.to_string();

    let pressed = match device {
        Device::Avd => tap_emulator(identifier, &after)?,
        Device::Vphone | Device::Studio => press_by_name(device, identifier, &after)?,
    };

    if pressed {
        Ok(())
    } else {
        Err(format!(
            "nothing to press with the accessibility id {identifier}"
        ))
    }
}

/// Taps what is labelled so: for controls Discord gives no accessibility id.
fn touch(device: Device, label: &str, seconds: u64) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(seconds);

    while !touched(device, label)? {
        if Instant::now() >= deadline {
            return Err(format!("nothing to touch is labelled {label}"));
        }

        std::thread::sleep(POLL_INTERVAL);
    }

    Ok(())
}

fn touched(device: Device, label: &str) -> Result<bool, String> {
    match device {
        Device::Studio => {
            let locator = json!({ "locator": format!("text:{label}") }).to_string();
            Ok(crate::mcp_sim::hand("tap", &locator).is_ok())
        }
        Device::Vphone => {
            let phone = crate::vphone_client::Client::new()?;
            let shown = phone.call("ui.tree", json!({}))?;

            let Some((x, y)) = center_of(&shown, label) else {
                return Ok(false);
            };

            phone.call("input.tap", json!({ "x": x, "y": y }))?;

            Ok(true)
        }
        Device::Avd => Err("touch is not made for the emulator yet; use press".into()),
    }
}

/// Where the frontmost element with that label is, in the points a tap takes. Discord writes a row's
/// label as its title, a comma and its description, so the title alone names the row.
pub fn center_of(shown: &Value, label: &str) -> Option<(f64, f64)> {
    let elements = shown["elements"].as_array()?;

    let labelled = |clickable: bool| {
        elements.iter().rfind(|element| {
            element["clickable"] == clickable
                && element["label"]
                    .as_str()
                    .and_then(|own| own.strip_prefix(label))
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with(", "))
        })
    };

    let element = labelled(true).or_else(|| labelled(false))?;

    Some((element["x"].as_f64()?, element["y"].as_f64()?))
}

fn in_test_channel(device: Device) -> bool {
    astral(device, &["dev", "status"])
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .is_some_and(|status| status["wire"]["channel"] == TEST_CHANNEL_ID)
}

fn walk(
    device: Device,
    way: &[&str],
    arrived: impl Fn() -> bool,
    missing: &str,
) -> Result<(), String> {
    let deadline = Instant::now() + WALK_LIMIT;

    while !arrived() {
        if Instant::now() >= deadline {
            return Err(format!("{missing} did not open"));
        }

        way.iter().any(|control| press(device, control, 0).is_ok());
        std::thread::sleep(SCREEN_CHANGE);
    }

    Ok(())
}

fn open_test_channel(device: Device) -> Result<(), String> {
    restart(device)?;

    if walk(
        device,
        &WAY_TO_LIST,
        || press(device, TEST_CHANNEL_ROW, 0).is_ok(),
        "the test channel's row",
    )
    .is_err()
    {
        open_through_poster(device)?;
    }

    std::thread::sleep(SCREEN_CHANGE);
    walk(
        device,
        &[],
        || in_test_channel(device) && on_screen(device, "id:composer"),
        "the test channel",
    )
}

/// Goes to the test channel when its server is scrolled out of the server list or in a closed folder.
fn open_through_poster(device: Device) -> Result<(), String> {
    astral(device, &["dev", "push", POSTER_FOLDER])?;
    let code = format!("astral.ui.open_channel('{TEST_CHANNEL_ID}')");

    astral(device, &["dev", "eval", POSTER, &code]).map(|_| ())
}

fn restart(device: Device) -> Result<(), String> {
    match device {
        Device::Vphone => crate::vphone_client::Client::new()?.reopen_discord()?,
        Device::Avd => astral(device, &["avd", "launch"]).map(|_| ())?,
        Device::Studio => return Ok(()),
    }

    walk(
        device,
        &[],
        || {
            on_screen(device, "id:you_bar_profile_button")
                && HOME_LISTS.iter().any(|row| in_discord_tree(device, row))
        },
        "Discord",
    )
}

fn open_voice_channel(device: Device) -> Result<(), String> {
    open(device, TEST_CHANNEL)?;
    press(device, "nav.back", 0)?;
    std::thread::sleep(SCREEN_CHANGE);

    let row = if device == Device::Studio {
        STUDIO_VOICE_ROW
    } else {
        VOICE_CHANNEL_ROW
    };

    press(device, row, 0)
}

fn open(device: Device, target: &str) -> Result<(), String> {
    if let Some(page) = target.strip_prefix("settings ") {
        let link = format!("astral://settings/{page}");
        return astral(device, &["dev", "open", &link]).map(|_| ());
    }

    if target == VOICE_CHANNEL {
        return open_voice_channel(device);
    }

    if device == Device::Studio {
        let mut arguments = vec![device.command(), "open"];
        arguments.extend(target.split_whitespace());
        return astral(device, &arguments).map(|_| ());
    }

    match target {
        TEST_CHANNEL => open_test_channel(device),
        "settings" => walk(
            device,
            &WAY_TO_SETTINGS,
            || on_screen(device, "id:settings.row.*"),
            "Discord's settings",
        ),
        _ => Err(format!(
            "open takes {TEST_CHANNEL}, {VOICE_CHANNEL}, settings or settings <page>, not {target}"
        )),
    }
}

fn evaluate(
    device: Device,
    plugin: &str,
    code: &str,
    expect: Option<&str>,
    seconds: u64,
) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(seconds);

    loop {
        let result = astral(device, &["dev", "eval", plugin, code])?;

        let Some(expected) = expect.filter(|expected| result != *expected) else {
            return Ok(());
        };

        if Instant::now() >= deadline {
            return Err(format!(
                "{plugin} returned {result:?}, expected {expected:?}"
            ));
        }

        std::thread::sleep(POLL_INTERVAL);
    }
}

fn screenshot(device: Device, output: &Path, name: &str) -> Result<(), String> {
    std::fs::create_dir_all(output).map_err(|error| format!("{}: {error}", output.display()))?;

    let extension = if device == Device::Studio {
        "png"
    } else {
        "jpg"
    };

    let file = output.join(format!("{name}.{extension}"));
    astral(
        device,
        &[device.command(), "screenshot", &file.to_string_lossy()],
    )
    .map(|_| ())
}

fn by_name(name: &str) -> [String; 2] {
    if name.starts_with("text:") || name.starts_with("id:") {
        [name.to_owned(), String::new()]
    } else {
        [format!("id:{name}"), format!("text:{name}")]
    }
}

fn hand_until(action: &str, name: &str, fields: &Value, seconds: u64) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(seconds);

    loop {
        let mut refused = String::new();

        for locator in by_name(name).iter().filter(|locator| !locator.is_empty()) {
            let mut body = fields.clone();
            body["locator"] = json!(locator);

            match crate::mcp_sim::hand(action, &body.to_string()) {
                Ok(_) => return Ok(()),
                Err(error) => refused = error,
            }
        }

        if Instant::now() >= deadline {
            return Err(refused);
        }

        std::thread::sleep(POLL_INTERVAL);
    }
}

/// The steps only the simulated phone can take: gestures by name, and what other people and Discord do.
fn studio_step(device: Device, step: &Step, seconds: u64) -> Option<Result<String, String>> {
    let (said, done): (String, Box<dyn Fn() -> Result<(), String> + '_>) =
        if let Some(name) = &step.hold {
            let fields = json!({ "hold": true, "after": step.after.unwrap_or(0) });
            (
                format!("hold {name}"),
                Box::new(move || hand_until("tap", name, &fields, seconds)),
            )
        } else if let Some(text) = &step.r#type {
            let into = step.into.as_deref().unwrap_or("composer");
            let fields = json!({ "text": text });
            (
                format!("type into {into}"),
                Box::new(move || hand_until("type", into, &fields, seconds)),
            )
        } else if let Some(name) = &step.submit {
            (
                format!("submit {name}"),
                Box::new(move || hand_until("submit", name, &json!({}), seconds)),
            )
        } else if let Some(name) = &step.slide {
            let fields = json!({ "value": step.to });
            (
                format!("slide {name}"),
                Box::new(move || hand_until("slide", name, &fields, seconds)),
            )
        } else if step.back == Some(true) {
            (
                "back".to_owned(),
                Box::new(|| crate::mcp_sim::hand("back", "").map(drop)),
            )
        } else if let Some(command) = &step.person {
            (
                format!("person {}", command["kind"].as_str().unwrap_or_default()),
                Box::new(|| crate::mcp_sim::person(&command.to_string())),
            )
        } else if let Some(event) = &step.receive {
            let data = step.data.as_deref().unwrap_or("{}");
            (
                format!("receive {event}"),
                Box::new(move || crate::mcp_sim::receive(event, data)),
            )
        } else if let Some(url) = &step.answer {
            (
                format!("answer {url}"),
                Box::new(move || crate::mcp_sim::answer(url)),
            )
        } else {
            return None;
        };

    if device != Device::Studio {
        return Some(Err(format!("{said} only works on the simulated phone")));
    }

    Some(done().map(|()| said))
}

pub fn run_step(device: Device, step: &Step, output: &Path) -> Result<String, String> {
    let patience = if device == Device::Studio {
        SIMULATED_PATIENCE
    } else {
        1
    };

    let seconds = step.seconds.unwrap_or(DEFAULT_WAIT_SECONDS) * patience;

    if let Some(done) = studio_step(device, step, seconds) {
        return done;
    }

    if let Some(folder) = &step.push {
        astral(device, &["dev", "push", folder])?;
        return Ok(format!("push {folder}"));
    }

    if let Some(target) = &step.open {
        open(device, target)?;
        return Ok(format!("open {target}"));
    }

    if let Some(identifier) = &step.press {
        press(device, identifier, step.after.unwrap_or(0))?;
        return Ok(format!("press {identifier}"));
    }

    if let Some(label) = &step.touch {
        touch(device, label, seconds)?;
        return Ok(format!("touch {label}"));
    }

    if let Some(locator) = &step.wait {
        wait_until(device, locator, true, seconds)?;
        return Ok(format!("wait {locator}"));
    }

    if let Some(locator) = &step.gone {
        wait_until(device, locator, false, seconds)?;
        return Ok(format!("gone {locator}"));
    }

    if let Some(code) = &step.eval {
        let plugin = step.plugin.as_deref().ok_or("an eval step needs plugin")?;
        evaluate(device, plugin, code, step.expect.as_deref(), seconds)?;
        return Ok(format!("eval in {plugin}"));
    }

    if let Some(name) = &step.screenshot {
        screenshot(device, output, name)?;
        return Ok(format!("screenshot {name}"));
    }

    if let Some(pause) = step.pause {
        std::thread::sleep(Duration::from_secs_f64(pause.clamp(0.0, 60.0)));
        return Ok(format!("pause {pause} s"));
    }

    Err(
        "a step needs one of push, open, press, touch, hold, type, submit, slide, back, person, receive, answer, wait, gone, eval, screenshot or pause"
            .into(),
    )
}

fn read_scenario(file: &Path) -> Result<(Scenario, String), String> {
    let text =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let scenario = toml::from_str(&text).map_err(|error| format!("{}: {error}", file.display()))?;

    Ok((scenario, text))
}

pub type AfterStep<'a> = dyn FnMut(usize, &Step) -> Result<(), String> + 'a;

fn run_scenario(device: Device, file: &Path, output: &Path) -> Result<(), String> {
    play_into(device, &Look::default(), file, output, &mut |_, _| Ok(()))
}

pub fn play(device: Device, look: &Look, file: &Path, after: &mut AfterStep) -> Result<(), String> {
    play_into(device, look, file, Path::new(OUTPUT), after)
}

fn play_into(
    device: Device,
    look: &Look,
    file: &Path,
    output: &Path,
    after: &mut AfterStep,
) -> Result<(), String> {
    let (scenario, text) = read_scenario(file)?;
    let plan = timeline::plan(&text)?;
    let _phone = (device == Device::Studio)
        .then(|| {
            RunningPhone::start(
                &Look {
                    scene: scenario.scene.clone(),
                    ..look.clone()
                },
                &[],
            )
        })
        .transpose()?;
    let opens_first = scenario
        .steps
        .first()
        .is_some_and(|step| step.open.as_deref() == Some(TEST_CHANNEL));

    if !opens_first {
        restart(device)?;
    }

    let replies = timeline::replies(&text)?;

    if !replies.is_empty() && device == Device::Studio {
        crate::mcp_sim::plan_answers(&replies)?;
    }

    let started = Instant::now();
    println!("{}", scenario.name);

    for (index, at) in plan {
        let step = &scenario.steps[index];
        std::thread::sleep(Duration::from_secs_f64(at).saturating_sub(started.elapsed()));

        match run_step(device, step, output) {
            Ok(done) => println!("  ✓ {done}"),
            Err(error) => {
                let _ = screenshot(device, output, &format!("failed-step-{}", index + 1));
                return Err(format!("{}: step {}: {error}", scenario.name, index + 1));
            }
        }

        after(index, step)?;
    }

    println!("  passed in {:.1} s", started.elapsed().as_secs_f64());
    Ok(())
}

const RECORD_POLL: Duration = Duration::from_millis(300);
const MINIMUM_RECORDED_PAUSE: f64 = 1.0;

pub struct RecordedPress {
    pub identifier: String,
    pub seconds_before: f64,
}

pub fn scenario_text(name: &str, presses: &[RecordedPress]) -> String {
    let mut text = format!("name = {}\n", toml::Value::String(name.to_owned()));

    for press in presses {
        if press.seconds_before >= MINIMUM_RECORDED_PAUSE {
            text.push_str(&format!(
                "\n[[steps]]\npause = {:.1}\n",
                press.seconds_before
            ));
        }

        text.push_str(&format!(
            "\n[[steps]]\npress = {}\n",
            toml::Value::String(press.identifier.clone())
        ));
    }

    text
}

fn presses_after(device: Device, after: u64) -> Result<Vec<(u64, String)>, String> {
    let reply = astral(device, &["dev", "presses", &after.to_string()])?;
    let parsed: Value = serde_json::from_str(&reply)
        .map_err(|error| format!("Failed to read the presses: {error}"))?;
    Ok(parsed
        .get("presses")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|press| {
            Some((
                press.get("sequence")?.as_u64()?,
                press.get("identifier")?.as_str()?.to_owned(),
            ))
        })
        .collect())
}

fn record(device: Device, file: &Path, seconds: u64) -> Result<(), String> {
    let mut after = presses_after(device, 0)?
        .last()
        .map_or(0, |(sequence, _)| *sequence);
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let mut previous = Instant::now();
    let mut recorded = Vec::new();
    println!("recording presses for {seconds} s");

    while Instant::now() < deadline {
        for (sequence, identifier) in presses_after(device, after)? {
            after = sequence;
            println!("  press {identifier}");
            recorded.push(RecordedPress {
                identifier,
                seconds_before: previous.elapsed().as_secs_f64(),
            });
            previous = Instant::now();
        }

        std::thread::sleep(RECORD_POLL);
    }

    let name = file.file_stem().map_or_else(
        || "recorded".into(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    std::fs::write(file, scenario_text(&name, &recorded))
        .map_err(|error| format!("{}: {error}", file.display()))?;
    println!("wrote {} presses to {}", recorded.len(), file.display());
    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("e2e")
        .string("device", "vphone")
        .string("output", OUTPUT)
        .string("seconds", "60")
        .parse(arguments)?;
    let device = Device::parse(&flags.get("device"))?;

    if let [command, file] = flags.rest.as_slice()
        && command == "record"
    {
        let seconds = flags
            .get("seconds")
            .parse()
            .map_err(|_| "--seconds is a number")?;
        return record(device, Path::new(file), seconds);
    }

    if flags.rest.is_empty() {
        return Err("give one or more scenario .toml files, or record <file>".into());
    }

    let output = PathBuf::from(flags.get("output"));
    let mut failures = Vec::new();

    for file in &flags.rest {
        if let Err(error) = run_scenario(device, Path::new(file), &output) {
            eprintln!("  ✗ {error}");
            failures.push(error);
        }
    }

    if failures.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} of {} scenarios failed",
            failures.len(),
            flags.rest.len()
        ))
    }
}
