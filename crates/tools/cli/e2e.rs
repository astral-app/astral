use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::Value;

use crate::flags::Flags;

const DEFAULT_WAIT_SECONDS: u64 = 10;
const POLL_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    name: String,
    #[serde(default)]
    steps: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    open: Option<String>,
    press: Option<String>,
    after: Option<u64>,
    wait: Option<String>,
    gone: Option<String>,
    seconds: Option<u64>,
    eval: Option<String>,
    plugin: Option<String>,
    expect: Option<String>,
    screenshot: Option<String>,
    pause: Option<f64>,
}

#[derive(Clone, Copy, PartialEq)]
enum Device {
    Vphone,
    Avd,
}

impl Device {
    fn parse(name: &str) -> Result<Self, String> {
        match name {
            "" | "vphone" | "ios" => Ok(Self::Vphone),
            "avd" | "android" => Ok(Self::Avd),
            other => Err(format!("device is vphone or avd, not {other}")),
        }
    }

    fn command(self) -> &'static str {
        match self {
            Self::Vphone => "vphone",
            Self::Avd => "avd",
        }
    }
}

fn astral(device: Device, arguments: &[&str]) -> Result<String, String> {
    let binary = std::env::current_exe()
        .map_err(|error| format!("Failed to find the astral binary: {error}"))?;
    let mut command = Command::new(binary);
    command.args(arguments);

    if device == Device::Avd {
        command.env("DEVICE", "android");
    } else {
        command.env_remove("DEVICE");
    }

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
    let field = |key: &str| node.get(key).and_then(Value::as_str).unwrap_or_default();

    if let Some(identifier) = locator.strip_prefix("id:") {
        return match identifier.strip_suffix('*') {
            Some(prefix) => field("identifier").starts_with(prefix),
            None => field("identifier") == identifier,
        };
    }

    let text = locator.strip_prefix("text:").unwrap_or(locator);
    field("text").contains(text) || field("label").contains(text)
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

fn on_screen(device: Device, locator: &str) -> bool {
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

fn press(device: Device, identifier: &str, after: u64) -> Result<(), String> {
    let after = after.to_string();
    let reply = astral(device, &["dev", "press", identifier, "--after", &after])?;
    let pressed = serde_json::from_str::<Value>(&reply)
        .ok()
        .and_then(|reply| reply.get("pressed").and_then(Value::as_bool))
        .unwrap_or(false);

    if pressed {
        Ok(())
    } else {
        Err(format!(
            "nothing to press with the accessibility id {identifier}"
        ))
    }
}

fn evaluate(device: Device, plugin: &str, code: &str, expect: Option<&str>) -> Result<(), String> {
    let result = astral(device, &["dev", "eval", plugin, code])?;

    match expect {
        Some(expected) if result != expected => Err(format!(
            "{plugin} returned {result:?}, expected {expected:?}"
        )),
        _ => Ok(()),
    }
}

fn screenshot(device: Device, output: &Path, name: &str) -> Result<(), String> {
    std::fs::create_dir_all(output).map_err(|error| format!("{}: {error}", output.display()))?;
    let file = output.join(format!("{name}.jpg"));
    astral(
        device,
        &[device.command(), "screenshot", &file.to_string_lossy()],
    )
    .map(|_| ())
}

fn run_step(device: Device, step: &Step, output: &Path) -> Result<String, String> {
    let seconds = step.seconds.unwrap_or(DEFAULT_WAIT_SECONDS);

    if let Some(target) = &step.open {
        let words: Vec<&str> = target.split_whitespace().collect();

        let mut arguments = match (device, words.first()) {
            (Device::Avd, Some(&"settings")) => vec!["avd", "settings"],
            _ => vec![device.command(), "open"],
        };

        let skipped = usize::from(arguments[1] == "settings");
        arguments.extend(words.iter().skip(skipped));
        astral(device, &arguments)?;
        return Ok(format!("open {target}"));
    }

    if let Some(identifier) = &step.press {
        press(device, identifier, step.after.unwrap_or(0))?;
        return Ok(format!("press {identifier}"));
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
        evaluate(device, plugin, code, step.expect.as_deref())?;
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

    Err("a step needs one of open, press, wait, gone, eval, screenshot or pause".into())
}

fn read_scenario(file: &Path) -> Result<Scenario, String> {
    let text =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    toml::from_str(&text).map_err(|error| format!("{}: {error}", file.display()))
}

fn run_scenario(device: Device, file: &Path, output: &Path) -> Result<(), String> {
    let scenario = read_scenario(file)?;
    let started = Instant::now();
    println!("{}", scenario.name);

    for (index, step) in scenario.steps.iter().enumerate() {
        match run_step(device, step, output) {
            Ok(done) => println!("  ✓ {done}"),
            Err(error) => {
                let _ = screenshot(device, output, &format!("failed-step-{}", index + 1));
                return Err(format!("{}: step {}: {error}", scenario.name, index + 1));
            }
        }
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
        .string("output", "e2e-output")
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
