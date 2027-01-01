use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::adb;
use crate::saved_files::SavedFiles;
use crate::usbmux;
use crate::vphone_client::{Client, DISCORD_BUNDLE_ID};
use crate::vphone_pretend;
use crate::vphone_ssh;
use astral_tools_build::files;
use astral_tools_build::flags::environment;
use astral_tools_build::repo;
use astral_tools_build::signing;

/// A busy computer answers late, and one without a simulated phone refuses at once.
const SIMULATED_PATIENCE: Duration = Duration::from_secs(20);

const POLL: Duration = Duration::from_millis(500);

const PAIRING_CODE_LENGTH: usize = 8;
const DEVICE_PORT: u16 = 9324;
pub const STUDIO: &str = "studio";
const PRETEND: &str = "pretend";
const STUDIO_PORT: u16 = 9326;

const USAGE: &str = "usage: astral dev <command>
  pair <code>            save the pairing code shown under Developer mode (the vphone needs none)
  tui                    a live view: plugins (toggle with space), device status, the log and a Lua prompt
  status                 the device's astral version and plugins
  push <plugin folder>   install a plugin and hot reload it
  push-files <file>...   replace files of installed packs and bundles, then reload in place
  bridge [--wireless]    let the studio at astral.llc push its plugin to this device; --wireless pairs a phone on this network by QR
  enable|disable <id>    turn an installed plugin on or off
  watch <plugin folder>  push the plugin every time a file in it changes
  eval <plugin id> <lua> run Lua inside a running plugin and print the result
  logs [-f]              print astral's log, following it with -f
  gateway <json file>    deliver a gateway payload to Discord locally, as if the gateway sent it (needs Staff DevTools)
  gateway record [seconds] [file]  record gateway dispatches for 30 s (or [seconds]) with ids and personal text replaced, as a studio fixture (gateway-fixture.json)
  restart                soft restart: reload plugins, the theme and icons in place without relaunching Discord
  emoji use <id>         switch emoji pack (discord for Discord's own)
  icons use <id>         switch icon pack (discord for Discord's own) and refresh icons in place
  fonts use <id>         switch font pack (discord for Discord's own)
  shaders use <id>       switch shader (discord for none)
  bundles use <id>       use every part of an installed bundle
  locale <tag>|reset     show astral in a locale (en-XA is the pseudo-locale); reset returns to Discord's
  network <action>       Discord API traffic, credentials masked: start, stop, clear, list, follow, show <id>, compare <on|off|report>
  tree [node] [--json]   the view tree on screen (or under a node): type, accessibility id, label and text
  at <x> <y>             the view drawn at a point given as fractions of the screen: its id, label, ids around it and frame
  tap <x> <y>            tap the phone at that point, as the studio's mirror does in Control
  hold <x> <y>           long-press the phone at that point: an addon's long action, or the nearest long-press gesture
  type <text>            add text to the focused field, or the composer
  replay <file>          play a recorded session (gateway dispatches and presses) on the phone, as the studio plays it on the simulator
  screen [--json]        what the device shows after astral's changes, with every property; needs screen keep
  screen <keep|forget>   start or stop keeping the shown screen, from the next launch of Discord
  activity [start|stop|clear]  what unsigned plugins ran, called and logged while recording
  activity fire <timer>  run a waiting timer now
  open <astral://link>   open an astral link in the app, such as astral://settings/plugins
  press <id[*]> [--after n]  press the Discord control with that accessibility id, as astral.ui.press does
  find <id[*]> [--after n]   where that control is on the screen, in the units a tap takes
  presses [after]        the accessibility ids pressed since sequence [after], numbered
  frames [seconds]       record for 10 s (or [seconds]) while you use Discord, then list the plugin hooks that ran during dropped frames
  trace startup [file]   save core's startup spans as a Perfetto trace (startup-trace.json) and list the slowest
  trace threads [seconds] [file]  record astral's spans and every runtime thread's busy time for up to 15 s (thread-trace.json)
  host <start|stop|clear|list|follow>  record the host calls Discord and astral send, decoded with field names
  host names [filter]    Phoenix host module, method and field numbers resolved on the device
  host call <M.method> [json] [body]  send a Phoenix host call; an object names its fields, other JSON is the argument; body is text
  theme list             the installed themes and the active one
  theme use <id>         switch to a theme; on-screen views recolour at once
  theme import <file>    convert an Unbound theme (JSON) into an astral theme and select it
  backup export [file]   write the device's settings backup (TOML) to a file or stdout
  backup import <file>   restore a settings backup on the device
  screenshot [file]      save what the device's screen shows as a PNG (astral-screenshot.png)
  background-refresh     run the system background refresh task now (sideloaded iOS IPA only)
  debug <dir> [--diagnostics]  save the debug card (and the diagnostics zip) the device would post with /debug
Needs Developer mode on. DEVICE=studio reaches a phone started with astral studio phone; DEVICE=pretend reaches the Pretend Discord app on the vphone; DEVICE=android (or android:<serial>) forwards the port with adb; another DEVICE value forwards it over USB; without it, over SSH to the vphone.";

#[derive(Clone)]
pub struct DevClient {
    base: String,
    pairing: String,
}

impl DevClient {
    pub fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
    ) -> Result<String, String> {
        let agent = crate::http::agent(Duration::from_secs(20));
        let mut request = ureq::http::Request::builder()
            .method(method)
            .uri(format!("{}{path}", self.base));

        if !self.pairing.is_empty() {
            request = request.header("X-Astral-Pairing", &self.pairing);
        }

        if body.is_some() {
            request = request.header("Content-Type", "application/json");
        }

        let request = request
            .body(body.unwrap_or_default())
            .map_err(|error| error.to_string())?;
        let response = agent.run(request).map_err(|error| error.to_string())?;
        crate::http::text(response)
    }

    pub fn json(&self, method: &str, path: &str, body: &Value) -> Result<String, String> {
        self.request(method, path, Some(body.to_string().into_bytes()))
    }
}

pub struct Dev {
    base: String,
    port: String,
    pairing: String,
    keep: Option<vphone_ssh::Forward>,
    usb: Option<usbmux::Forward>,
}

fn pairing_path() -> PathBuf {
    PathBuf::from(environment("HOME")).join(".config/astral/dev-pairing")
}

fn stored_pairing() -> String {
    let configured = environment("ASTRAL_DEV_PAIRING");

    if !configured.is_empty() {
        return configured.trim().to_uppercase();
    }

    std::fs::read_to_string(pairing_path())
        .unwrap_or_default()
        .trim()
        .to_uppercase()
}

fn save_pairing(code: &str) -> Result<(), String> {
    let code = code.trim().replace('-', "").to_uppercase();

    if code.len() != PAIRING_CODE_LENGTH {
        return Err("a pairing code has 8 characters; it is shown under Developer mode in astral's settings".into());
    }

    std::fs::create_dir_all(pairing_path().parent().unwrap_or(Path::new("/")))
        .map_err(|error| error.to_string())?;
    std::fs::write(pairing_path(), format!("{code}\n")).map_err(|error| error.to_string())
}

fn vphone_pairing(bundle: &str) -> Result<String, String> {
    let client = Client::new()?;
    let info = client.app_info(bundle)?;
    let data = info["data_path"]
        .as_str()
        .ok_or_else(|| format!("{bundle} has no data yet"))?;
    let output = vphone_ssh::run(
        "vphone",
        &format!(
            "cat {}",
            vphone_ssh::shell_quote(&format!("{data}/Documents/astral/dev-pairing-code"))
        ),
        true,
    )
    .map_err(|error| format!("read the pairing code: {error}"))?;
    let code = output.trim().to_uppercase();

    if code.len() != PAIRING_CODE_LENGTH || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("the pairing code is not ready yet".into());
    }

    Ok(code)
}

fn android_serial(device: &str) -> Option<String> {
    if device == "android" {
        return Some(String::new());
    }

    device.strip_prefix("android:").map(str::to_owned)
}

fn android_pairing(serial: &str) -> String {
    let Ok(device) = adb::open(serial) else {
        return String::new();
    };

    let path = "/data/data/com.discord/files/astral/dev-pairing-code";
    [
        device.root_shell(&format!("cat {path}")),
        device.shell(&format!("cat {path}")),
    ]
    .into_iter()
    .flatten()
    .map(|code| code.trim().to_owned())
    .find(|code| code.len() == PAIRING_CODE_LENGTH)
    .unwrap_or_default()
}

pub fn studio_port() -> String {
    Some(environment("ASTRAL_STUDIO_PORT"))
        .filter(|port| !port.is_empty())
        .unwrap_or_else(|| STUDIO_PORT.to_string())
}

impl Default for Dev {
    fn default() -> Dev {
        Dev::new()
    }
}

impl Dev {
    pub fn new() -> Dev {
        let port = Some(environment("ASTRAL_DEV_PORT"))
            .filter(|port| !port.is_empty())
            .unwrap_or_else(|| {
                if environment("DEVICE") == STUDIO {
                    studio_port()
                } else {
                    DEVICE_PORT.to_string()
                }
            });

        Dev {
            base: format!("http://127.0.0.1:{port}"),
            port,
            pairing: stored_pairing(),
            keep: None,
            usb: None,
        }
    }

    pub fn studio() -> Dev {
        let port = studio_port();

        Dev {
            base: format!("http://127.0.0.1:{port}"),
            port,
            pairing: String::new(),
            keep: None,
            usb: None,
        }
    }

    pub fn reachable(&self) -> bool {
        self.answers_within(Duration::from_secs(1))
    }

    fn answers_within(&self, patience: Duration) -> bool {
        crate::http::agent(patience)
            .get(&format!("{}/status", self.base))
            .call()
            .is_ok_and(|response| crate::http::status(&response) < 500)
    }

    fn wait_reachable(&self, attempts: usize) -> bool {
        for _ in 0..attempts {
            if self.reachable() {
                return true;
            }

            std::thread::sleep(Duration::from_millis(500));
        }

        false
    }

    pub fn forward(&mut self) -> Result<(), String> {
        let device = environment("DEVICE");

        if device == STUDIO {
            return if self.answers_within(SIMULATED_PATIENCE) {
                Ok(())
            } else {
                Err("no simulated phone is running; start one with astral studio phone".into())
            };
        }

        if let Some(serial) = android_serial(&device) {
            if self.pairing.is_empty() {
                self.pairing = android_pairing(&serial);
            }

            adb::open(&serial)?.forward(&self.port)?;
            return if self.reachable() {
                Ok(())
            } else {
                Err("astral's development server is not reachable on Android; turn on Developer mode and relaunch Discord".into())
            };
        }

        let is_pretend = device == PRETEND;
        let on_vphone = device.is_empty() || is_pretend;

        let bundle = if is_pretend {
            vphone_pretend::BUNDLE_ID
        } else {
            DISCORD_BUNDLE_ID
        };

        if on_vphone
            && self.pairing.is_empty()
            && let Ok(code) = vphone_pairing(bundle)
        {
            self.pairing = code;
        }

        if self.reachable() {
            return Ok(());
        }

        if on_vphone {
            let forward = vphone_ssh::forward("vphone", &self.port).map_err(|error| {
                format!("set DEVICE for a USB device, or boot the vphone: {error}")
            })?;
            self.keep = Some(forward);
            return if self.wait_reachable(20) {
                Ok(())
            } else {
                Err("astral's development server is not reachable on the vphone; turn on Developer mode and relaunch Discord".into())
            };
        }

        self.usb = Some(usbmux::forward(&device, &self.port)?);

        if self.wait_reachable(10) {
            Ok(())
        } else {
            Err("astral's development server is not reachable; turn on Developer mode".into())
        }
    }

    pub fn client(&self) -> DevClient {
        DevClient {
            base: self.base.clone(),
            pairing: self.pairing.clone(),
        }
    }

    pub fn request(
        &self,
        method: &str,
        path: &str,
        body: Option<Vec<u8>>,
    ) -> Result<String, String> {
        self.client().request(method, path, body)
    }

    pub fn json(&self, method: &str, path: &str, body: &Value) -> Result<String, String> {
        self.client().json(method, path, body)
    }

    pub fn push(&self, folder: &Path) -> Result<(), String> {
        let reply = self.upload(folder)?;
        println!("{reply}");

        for (file, reason) in skipped_files(&reply) {
            eprintln!("{file} is not on the phone: {reason}");
        }

        if serde_json::from_str::<Value>(&reply).is_ok_and(|reply| reply["kept"] == true) {
            eprintln!("It did not start, so the version that worked before runs again.");
        }

        Ok(())
    }

    pub fn upload(&self, folder: &Path) -> Result<String, String> {
        let manifest = signing::read_manifest(folder)?;
        let manifest_text = repo::read(&folder.join("manifest.toml"))?;
        let main = repo::read(&folder.join(&manifest.main))?;
        let mut modules = BTreeMap::new();

        for path in signing::plugin_modules(folder)? {
            if path != manifest.main {
                modules.insert(path.clone(), repo::read(&folder.join(&path))?);
            }
        }

        let settings_schema = folder.join("settings.toml");

        if settings_schema.is_file() {
            modules.insert("settings.toml".to_owned(), repo::read(&settings_schema)?);
        }

        for translation in files::glob(&folder.join("i18n/*.toml")) {
            modules.insert(
                format!(
                    "i18n/{}",
                    translation
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                ),
                repo::read(&translation)?,
            );
        }

        let mut assets = BTreeMap::new();
        files::walk(folder, &|_| false, &mut |file| {
            let extension = file
                .extension()
                .map(|extension| extension.to_string_lossy().to_lowercase())
                .unwrap_or_default();

            if ["wgsl", "mp3", "m4a", "wav", "caf", "aac", "png", "webp"]
                .contains(&extension.as_str())
                && let (Ok(relative), Ok(data)) = (file.strip_prefix(folder), std::fs::read(file))
            {
                assets.insert(repo::text(relative), STANDARD.encode(data));
            }
        });
        self.json(
            "PUT",
            "/plugin",
            &json!({"manifest": manifest_text, "main": main, "modules": modules, "assets": assets}),
        )
    }

    fn push_pack_file(&self, file: &str) -> Result<(), String> {
        let pack = repo::pack_folders()?
            .into_iter()
            .find(|folder| repo::path(&[file]).starts_with(folder))
            .ok_or_else(|| format!("{file} is not a file of a pack or bundle"))?;
        let source = repo::path(&[file]);
        let relative = source
            .strip_prefix(&pack)
            .map_err(|error| error.to_string())?;
        let mut body = json!({
            "folder": pack.parent().map(signing::name_of).unwrap_or_default(),
            "id": signing::read_manifest(&pack)?.id,
            "path": repo::text(relative),
        });

        if let Ok(data) = std::fs::read(&source) {
            body["data"] = json!(STANDARD.encode(data));
        }

        let reply = self.json("PUT", "/pack/file", &body)?;
        println!("{file}: {}", reply.trim());
        Ok(())
    }

    fn push_pack_files(&self, edited: &[String]) -> Result<(), String> {
        for file in edited {
            self.push_pack_file(file)?;
        }

        println!("{}", self.json("POST", "/reload", &json!({}))?.trim());
        Ok(())
    }

    fn apply_settings(&self, folder: &Path) -> Result<String, String> {
        let manifest = signing::read_manifest(folder)?;
        let settings = repo::read(&folder.join("settings.toml"))?;

        self.json(
            "PUT",
            "/plugin/settings",
            &json!({"id": manifest.id, "settings": settings}),
        )
    }

    fn push_changes(&self, folder: &Path, changed: &[std::path::PathBuf]) {
        let only_settings = changed.iter().all(|file| {
            file.strip_prefix(folder)
                .is_ok_and(|path| path == Path::new("settings.toml"))
        });

        if only_settings && let Ok(reply) = self.apply_settings(folder) {
            println!("{reply}");
            return;
        }

        if let Err(error) = self.push(folder) {
            eprintln!("{error}");
        }
    }

    fn watch(&self, folder: &Path) -> Result<(), String> {
        let saved = SavedFiles::in_folders(&[folder.to_path_buf()], &[], POLL);
        let mut seen = saved_at(folder);
        self.push(folder)?;

        loop {
            saved.wait();
            saved.settle();
            let now = saved_at(folder);
            let changed = changed_between(&seen, &now);
            seen = now;

            if !changed.is_empty() {
                self.push_changes(folder, &changed);
            }
        }
    }

    fn logs(&self, follow: bool) -> Result<(), String> {
        let mut since = 0;

        loop {
            let reply = self.request("GET", &format!("/logs?since={since}"), None)?;
            let lines: Vec<Value> =
                serde_json::from_str(&reply).map_err(|error| error.to_string())?;

            for entry in lines {
                eprintln!(
                    "{}",
                    entry
                        .get("line")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                );
                since = entry.get("id").and_then(Value::as_i64).unwrap_or(since);
            }

            if !follow {
                return Ok(());
            }

            std::thread::sleep(Duration::from_secs(1));
        }
    }
}

type SavedAt = BTreeMap<PathBuf, SystemTime>;

/// When each file of a folder was last saved.
fn saved_at(folder: &Path) -> SavedAt {
    let mut found = BTreeMap::new();

    files::walk(folder, &|_| false, &mut |file| {
        if let Ok(modified) = std::fs::metadata(file).and_then(|metadata| metadata.modified()) {
            found.insert(file.to_path_buf(), modified);
        }
    });

    found
}

/// The files that are new, saved again or gone, also when one was replaced by an older copy.
pub fn changed_between(before: &SavedAt, now: &SavedAt) -> Vec<PathBuf> {
    let saved = now
        .iter()
        .filter(|(file, at)| before.get(*file) != Some(*at))
        .map(|(file, _)| file.clone());
    let gone = before
        .keys()
        .filter(|file| !now.contains_key(*file))
        .cloned();

    saved.chain(gone).collect()
}

/// The files of a push the phone did not take, with its reasons.
pub fn skipped_files(reply: &str) -> BTreeMap<String, String> {
    serde_json::from_str::<Value>(reply)
        .ok()
        .and_then(|reply| serde_json::from_value(reply["skipped"].clone()).ok())
        .unwrap_or_default()
}

fn print_indented(reply: &str) {
    match serde_json::from_str::<Value>(reply) {
        Ok(value) => println!(
            "{}",
            serde_json::to_string_pretty(&value).unwrap_or_default()
        ),
        Err(_) => println!("{reply}"),
    }
}

pub fn reload_in_place() -> Result<String, String> {
    let mut dev = Dev::new();
    dev.forward()?;
    let reply = dev.json("POST", "/reload", &json!({}))?;

    if !reply.contains("\"theme\"") {
        return Err(reply.trim().to_owned());
    }

    Ok(reply.trim().to_owned())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err(USAGE.into());
    };

    let rest = &arguments[1..];

    if command == "bridge" && rest.first().map(String::as_str) == Some("--wireless") {
        return crate::dev_bridge::serve_wireless();
    }

    if command == "pair" {
        let [code] = rest else {
            return Err(USAGE.into());
        };

        save_pairing(code)?;
        println!("saved the pairing code to {}", pairing_path().display());
        return Ok(());
    }

    let mut dev = Dev::new();
    dev.forward()?;
    let read = |path: &str| std::fs::read(path).map_err(|error| format!("{path}: {error}"));

    match (command, rest) {
        ("tui", _) => crate::dev_tui::run(&dev.client())?,
        ("bridge", _) => crate::dev_bridge::serve(&dev.client())?,
        ("status", _) => print_indented(&dev.request("GET", "/status", None)?),
        ("push", [folder, ..]) => dev.push(Path::new(folder))?,
        ("push-files", [_, ..]) => dev.push_pack_files(rest)?,
        ("watch", [folder, ..]) => dev.watch(Path::new(folder))?,
        ("enable" | "disable", [id]) => println!(
            "{}",
            dev.json(
                "POST",
                "/plugin/enabled",
                &json!({"id": id, "enabled": command == "enable"})
            )?
            .trim()
        ),
        ("enable" | "disable", _) => {
            return Err(format!("usage: astral dev {command} <plugin id>"));
        }
        ("eval", [plugin, code, ..]) => {
            let reply = dev.json("POST", "/eval", &json!({"plugin": plugin, "code": code}))?;
            let parsed: Value = serde_json::from_str(&reply).map_err(|error| error.to_string())?;
            println!(
                "{}",
                parsed
                    .get("result")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
            );
        }
        ("logs", _) => dev.logs(rest.first().is_some_and(|flag| flag == "-f"))?,
        ("emoji", [use_, id]) if use_ == "use" => {
            println!("{}", dev.json("POST", "/emoji-pack", &json!({"id": id}))?)
        }
        ("bundles", [use_, id]) if use_ == "use" => {
            println!("{}", dev.json("POST", "/bundle", &json!({"id": id}))?)
        }
        ("icons", [use_, id]) if use_ == "use" => {
            println!("{}", dev.json("POST", "/icon-pack", &json!({"id": id}))?)
        }
        ("network", [action, ..]) => network(&dev, action, rest.get(1).map(String::as_str))?,
        ("host", [action])
            if ["start", "stop", "clear", "list", "follow"].contains(&action.as_str()) =>
        {
            host_log(&dev, action)?
        }
        ("host", [names, rest @ ..]) if names == "names" => println!(
            "{}",
            dev.json(
                "POST",
                "/host-call",
                &json!({"names": rest.first().map_or("", String::as_str)})
            )?
        ),
        ("host", [call, method, rest @ ..]) if call == "call" => {
            let arguments: Value = match rest.first() {
                Some(text) => serde_json::from_str(text)
                    .map_err(|error| format!("Failed to read the host call arguments: {error}"))?,
                None => Value::Null,
            };

            println!(
                "{}",
                dev.json(
                    "POST",
                    "/host-call",
                    &json!({"method": method, "arguments": arguments, "body": rest.get(1)})
                )?
            );
        }
        ("fonts", [use_, id]) if use_ == "use" => {
            println!("{}", dev.json("POST", "/font-pack", &json!({"id": id}))?)
        }
        ("shaders", [use_, id]) if use_ == "use" => {
            println!("{}", dev.json("POST", "/shader", &json!({"id": id}))?)
        }
        ("locale", [tag]) => println!("{}", dev.json("POST", "/locale", &json!({"locale": tag}))?),
        ("tree", _) => tree(&dev, rest)?,
        ("at" | "tap" | "hold", [x, y]) => {
            let fraction = |text: &str| {
                text.parse::<f64>()
                    .ok()
                    .filter(|value| (0.0..=1.0).contains(value))
                    .ok_or_else(|| format!("{text} is not a fraction of the screen from 0 to 1"))
            };

            let route = format!("/{command}");
            println!(
                "{}",
                dev.json(
                    "POST",
                    &route,
                    &json!({"x": fraction(x)?, "y": fraction(y)?})
                )?
            );
        }
        ("type", [text]) => println!("{}", dev.json("POST", "/type", &json!({"text": text}))?),
        ("replay", [file]) => replay(&dev, &read(file)?)?,
        ("screen", [action]) if action == "keep" || action == "forget" => {
            dev.json("POST", "/screen", &json!({ "keep": action == "keep" }))?;
            println!("relaunch Discord for this to take effect");
        }
        ("screen", _) => screen(&dev, rest)?,
        ("presses", rest) => {
            let after = rest.first().map_or(Ok(0), |value| {
                value
                    .parse::<u64>()
                    .map_err(|_| format!("not a number: {value}"))
            })?;
            println!(
                "{}",
                dev.json("POST", "/presses", &json!({"after": after}))?
            )
        }
        ("activity", rest) => activity(&dev, rest)?,
        ("open", [link]) => println!("{}", dev.json("POST", "/open", &json!({"link": link}))?),
        ("press" | "find", [identifier, rest @ ..]) => {
            let after = rest
                .iter()
                .position(|flag| flag == "--after")
                .and_then(|index| rest.get(index + 1))
                .map_or(Ok(0), |value| {
                    value
                        .parse::<u64>()
                        .map_err(|_| format!("not a number: {value}"))
                })?;
            println!(
                "{}",
                dev.json(
                    "POST",
                    "/press",
                    &json!({"identifier": identifier, "after": after, "locate": command == "find"})
                )?
            )
        }
        ("frames", seconds) => frames(
            &dev,
            seconds.first().map_or(Ok(FRAME_SECONDS), |seconds| {
                seconds
                    .parse()
                    .map_err(|_| format!("not a number of seconds: {seconds}"))
            })?,
        )?,
        ("trace", [startup, file @ ..]) if startup == "startup" => {
            trace_startup(&dev, file.first().map_or(STARTUP_TRACE, String::as_str))?
        }
        ("trace", [threads, rest @ ..]) if threads == "threads" => {
            let seconds = rest.first().map_or(Ok(THREAD_SECONDS), |seconds| {
                seconds
                    .parse::<f64>()
                    .map_err(|_| format!("not a number of seconds: {seconds}"))
            })?;
            trace_threads(
                &dev,
                seconds,
                rest.get(1).map_or(THREAD_TRACE, String::as_str),
            )?
        }
        ("gateway", [record, rest @ ..]) if record == "record" => record_gateway(&dev, rest)?,
        ("gateway", [file]) => println!("{}", dev.request("POST", "/gateway", Some(read(file)?))?),
        ("background-refresh", _) => {
            println!("{}", dev.json("POST", "/background-refresh", &json!({}))?)
        }
        ("restart", _) => println!("{}", dev.json("POST", "/reload", &json!({}))?),
        ("theme", [list]) if list == "list" => println!("{}", dev.request("GET", "/themes", None)?),
        ("theme", [use_, id]) if use_ == "use" => {
            println!("{}", dev.json("POST", "/theme", &json!({"id": id}))?)
        }
        ("theme", [import, file, ..]) if import == "import" => println!(
            "{}",
            dev.request("POST", "/unbound-theme", Some(read(file)?))?
        ),
        ("backup", [export, rest @ ..]) if export == "export" => {
            let reply = dev.request("GET", "/backup", None)?;
            let backup = serde_json::from_str::<Value>(&reply)
                .map_err(|error| error.to_string())?
                .get("backup")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();

            match rest.first() {
                Some(file) => std::fs::write(file, backup).map_err(|error| error.to_string())?,
                None => print!("{backup}"),
            }
        }
        ("debug", [directory, rest @ ..]) => {
            let diagnostics = rest.iter().any(|flag| flag == "--diagnostics");
            let reply = dev.json("POST", "/debug", &json!({"diagnostics": diagnostics}))?;
            let reply: Value = serde_json::from_str(&reply).map_err(|error| error.to_string())?;
            std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;

            for (key, name) in [
                ("card", "astral-debug.png"),
                ("diagnostics", "astral-diagnostics.zip"),
            ] {
                if let Some(encoded) = reply.get(key).and_then(Value::as_str) {
                    let bytes = STANDARD
                        .decode(encoded)
                        .map_err(|_| format!("{key} is not base64"))?;
                    std::fs::write(std::path::Path::new(directory).join(name), bytes)
                        .map_err(|error| error.to_string())?;
                }
            }

            println!(
                "{}",
                reply.get("alt").and_then(Value::as_str).unwrap_or_default()
            );
        }
        ("screenshot", rest) => {
            let file = rest.first().map_or("astral-screenshot.png", String::as_str);
            let reply: Value = serde_json::from_str(&dev.request("GET", "/screenshot", None)?)
                .map_err(|error| error.to_string())?;
            let png = reply
                .get("png_base64")
                .and_then(Value::as_str)
                .ok_or("the device sent no screenshot")?;
            let bytes = STANDARD
                .decode(png)
                .map_err(|_| "the screenshot is not base64".to_owned())?;
            std::fs::write(file, bytes).map_err(|error| error.to_string())?;
            println!("{file}");
        }
        ("backup", [import, file]) if import == "import" => {
            let text = String::from_utf8_lossy(&read(file)?).into_owned();
            println!("{}", dev.json("POST", "/backup", &json!({"backup": text}))?);
        }
        _ => return Err(USAGE.into()),
    }

    Ok(())
}

fn activity_line(entry: &Value) -> String {
    let text = |name: &str| entry[name].as_str().unwrap_or_default().to_owned();

    let happened = match entry["kind"].as_str().unwrap_or_default() {
        "run" => format!(
            "{} ×{} {:.2} ms {}",
            text("stage"),
            entry["times"],
            entry["ms"].as_f64().unwrap_or_default(),
            text("error")
        ),
        "call" => format!("  {}{}", text("path"), entry["arguments"]),
        "gateway" => format!("  {} {}", text("type"), text("outcome")),
        _ => format!("  {}", text("text")),
    };

    format!(
        "{:>9.0} ms  {:<28} {}",
        entry["at"].as_f64().unwrap_or_default(),
        text("plugin"),
        happened.trim_end()
    )
}

fn activity(dev: &Dev, arguments: &[String]) -> Result<(), String> {
    let request = match arguments {
        [] => json!({}),
        [action] if action == "start" => json!({ "record": true, "clear": true }),
        [action] if action == "stop" => json!({ "record": false }),
        [action] if action == "clear" => json!({ "clear": true }),
        [action, timer] if action == "fire" => {
            let timer = timer
                .parse::<u64>()
                .map_err(|_| format!("not a timer's number: {timer}"))?;
            json!({ "fire": timer })
        }
        _ => return Err(USAGE.into()),
    };

    let reply: Value = serde_json::from_str(&dev.json("POST", "/activity", &request)?)
        .map_err(|error| error.to_string())?;

    for entry in reply["entries"].as_array().into_iter().flatten() {
        println!("{}", activity_line(entry));
    }

    for timer in reply["timers"].as_array().into_iter().flatten() {
        println!(
            "timer {}  {}  every {} ms",
            timer["id"],
            timer["plugin"].as_str().unwrap_or_default(),
            timer["interval"]
        );
    }

    if reply["recording"] != true {
        println!("not recording; start with astral dev activity start");
    } else if reply["entries"].as_array().is_none_or(Vec::is_empty) {
        println!("recording; no unsigned plugin has done anything yet");
    }

    Ok(())
}

fn network_page(dev: &Dev, body: &Value) -> Result<Value, String> {
    let reply = dev.json("POST", "/network", body)?;
    serde_json::from_str(&reply).map_err(|error| error.to_string())
}

fn network_line(entry: &Value) -> String {
    let status = entry
        .get("status")
        .and_then(Value::as_i64)
        .map_or_else(|| "…".to_owned(), |status| status.to_string());
    let duration = entry
        .get("durationMs")
        .and_then(Value::as_i64)
        .map_or_else(String::new, |duration| format!("{duration} ms"));
    format!(
        "{:>5} {:>4} {:<6} {:>8}  {}  {}",
        entry["id"],
        status,
        entry["method"].as_str().unwrap_or_default(),
        duration,
        entry["url"].as_str().unwrap_or_default(),
        entry["outcome"].as_str().unwrap_or_default(),
    )
}

fn network(dev: &Dev, action: &str, argument: Option<&str>) -> Result<(), String> {
    match action {
        "start" | "stop" => {
            let page = network_page(
                dev,
                &json!({ "recording": action == "start", "after": u64::MAX }),
            )?;
            println!("recording: {}", page["recording"]);
        }
        "clear" => {
            network_page(dev, &json!({ "clear": true, "after": u64::MAX }))?;
        }
        "list" => {
            for entry in network_page(dev, &json!({}))?["requests"]
                .as_array()
                .into_iter()
                .flatten()
            {
                println!("{}", network_line(entry));
            }
        }
        "show" => {
            let wanted = argument
                .and_then(|id| id.parse::<u64>().ok())
                .ok_or("usage: astral dev network show <id>")?;
            let page = network_page(dev, &json!({}))?;
            let entry = page["requests"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|entry| entry["id"].as_u64() == Some(wanted))
                .ok_or_else(|| format!("no request {wanted}"))?;
            print_indented(&entry.to_string());
        }
        "compare" => {
            let request = match argument {
                Some("on") => json!({ "compare": true, "compared": true }),
                Some("off") => json!({ "compare": false, "compared": true }),
                _ => json!({ "compared": true }),
            };

            print_indented(&network_page(dev, &request)?.to_string());
        }
        "follow" => {
            network_page(dev, &json!({ "recording": true, "after": u64::MAX }))?;
            let mut printed = std::collections::BTreeSet::new();
            let mut from = 0;

            loop {
                let page = network_page(dev, &json!({ "after": from }))?;
                let mut waiting = None;

                for entry in page["requests"].as_array().into_iter().flatten() {
                    let id = entry["id"].as_u64().unwrap_or_default();
                    let settled = entry.get("status").is_some_and(|status| !status.is_null())
                        || entry["outcome"] == "blocked";

                    if !settled {
                        waiting = waiting.or(Some(id));
                    } else if printed.insert(id) {
                        println!("{}", network_line(entry));
                    }

                    if waiting.is_none() {
                        from = id;
                    }
                }

                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
        _ => {
            return Err(
                "usage: astral dev network <start|stop|clear|list|follow|show <id>|compare <on|off|report>>".into(),
            );
        }
    }

    Ok(())
}

fn host_page(dev: &Dev, body: &Value) -> Result<Value, String> {
    let reply = dev.json("POST", "/host-call", body)?;
    serde_json::from_str(&reply).map_err(|error| error.to_string())
}

const FRAME_SECONDS: u64 = 10;

const GATEWAY_SECONDS: u64 = 30;
const GATEWAY_FIXTURE: &str = "gateway-fixture.json";

fn replay(dev: &Dev, recording: &[u8]) -> Result<(), String> {
    let recording: Value = serde_json::from_slice(recording)
        .map_err(|error| format!("Failed to read the recording: {error}"))?;
    let steps = astral_core::app::drive::steps(&recording);
    let started = std::time::Instant::now();

    for step in &steps {
        let due = std::time::Duration::from_millis(step["after"].as_u64().unwrap_or_default());

        if let Some(wait) = due.checked_sub(started.elapsed()) {
            std::thread::sleep(wait);
        }

        let route = step["route"].as_str().unwrap_or_default();
        let reply = dev.json(
            step["method"].as_str().unwrap_or("POST"),
            route,
            &step["body"],
        )?;
        println!("{:>9} ms  {route}  {reply}", due.as_millis());
    }

    println!("replayed {} steps", steps.len());

    Ok(())
}

fn record_gateway(dev: &Dev, rest: &[String]) -> Result<(), String> {
    let seconds = rest.first().map_or(Ok(GATEWAY_SECONDS), |seconds| {
        seconds
            .parse::<u64>()
            .map_err(|_| format!("not a number of seconds: {seconds}"))
    })?;
    let file = rest.get(1).map_or(GATEWAY_FIXTURE, String::as_str);
    dev.json("POST", "/gateway/record", &json!({ "on": true }))?;
    println!("recording gateway dispatches for {seconds}s; use Discord on the device now");
    std::thread::sleep(std::time::Duration::from_secs(seconds));
    let reply = dev.json("POST", "/gateway/record", &json!({ "on": false }))?;
    let events: Value = serde_json::from_str(&reply)
        .map_err(|error| format!("Failed to read the gateway recording: {error}"))?;
    let count = events.as_array().map_or(0, Vec::len);
    let pretty = serde_json::to_string_pretty(&events).map_err(|error| error.to_string())?;
    std::fs::write(file, pretty)
        .map_err(|error| format!("Failed to write the gateway fixture {file}: {error}"))?;
    println!("wrote {count} dispatches to {file}; load it in the studio's Events tab");

    Ok(())
}

fn frames(dev: &Dev, seconds: u64) -> Result<(), String> {
    dev.json("POST", "/frames", &json!({ "on": true }))?;
    println!("recording frames for {seconds}s; use Discord on the device now");
    std::thread::sleep(std::time::Duration::from_secs(seconds));
    let reply = dev.json("POST", "/frames", &json!({ "on": false }))?;
    let report: Value = serde_json::from_str(&reply)
        .map_err(|error| format!("Failed to read the frame report: {error}"))?;
    println!("{}", frame_summary(&report));

    for culprit in report["culprits"].as_array().into_iter().flatten() {
        println!(
            "{:>9.2} ms {:>5} frames  {} ({})",
            culprit["ms"].as_f64().unwrap_or_default(),
            culprit["frames"].as_u64().unwrap_or_default(),
            culprit["plugin"].as_str().unwrap_or_default(),
            culprit["stage"].as_str().unwrap_or_default()
        );
    }

    Ok(())
}

fn frame_summary(report: &Value) -> String {
    let number = |key: &str| report[key].as_f64().unwrap_or_default();
    format!(
        "{} frames, {} dropped ({:.0} ms) at a {:.1} ms budget; {} dropped with no plugin hook running",
        number("frames"),
        number("dropped"),
        number("droppedMs"),
        number("budgetMs"),
        number("unattributed")
    )
}

const STARTUP_TRACE: &str = "startup-trace.json";
const SLOWEST_SPANS: usize = 12;

const THREAD_SECONDS: f64 = 5.0;
const THREAD_TRACE: &str = "thread-trace.json";
const BUSIEST_THREADS: usize = 12;

fn trace_threads(dev: &Dev, seconds: f64, file: &str) -> Result<(), String> {
    let reply = dev.json("POST", "/trace/threads", &json!({ "seconds": seconds }))?;
    let trace: Value = serde_json::from_str(&reply)
        .map_err(|error| format!("Failed to read the thread trace: {error}"))?;
    std::fs::write(file, &reply)
        .map_err(|error| format!("Failed to write the thread trace {file}: {error}"))?;
    let events = trace["traceEvents"].as_array().cloned().unwrap_or_default();
    let names: std::collections::HashMap<u64, &str> = events
        .iter()
        .filter(|event| event["name"] == "thread_name" && event["pid"] == 2)
        .filter_map(|event| Some((event["tid"].as_u64()?, event["args"]["name"].as_str()?)))
        .collect();
    let mut busy: std::collections::HashMap<u64, f64> = std::collections::HashMap::new();

    for event in events.iter().filter(|event| event["cat"] == "runtime") {
        if let (Some(thread), Some(cpu)) = (event["tid"].as_u64(), event["args"]["cpuMs"].as_f64())
        {
            *busy.entry(thread).or_default() += cpu;
        }
    }

    let mut ranked: Vec<(u64, f64)> = busy.into_iter().collect();
    ranked.sort_by(|left, right| right.1.total_cmp(&left.1));
    println!("wrote {file}; open it at https://ui.perfetto.dev");

    for (thread, milliseconds) in ranked.iter().take(BUSIEST_THREADS) {
        let name = names.get(thread).copied().unwrap_or("?");
        println!("{milliseconds:>9.2} ms cpu  {name}");
    }

    Ok(())
}

fn trace_startup(dev: &Dev, file: &str) -> Result<(), String> {
    let reply = dev.request("GET", "/trace", None)?;
    let trace: Value = serde_json::from_str(&reply)
        .map_err(|error| format!("Failed to read the startup trace: {error}"))?;
    std::fs::write(file, &reply)
        .map_err(|error| format!("Failed to write the startup trace {file}: {error}"))?;
    let mut spans: Vec<(&str, f64)> = trace["traceEvents"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|event| event["ph"] == "X")
        .filter_map(|event| Some((event["name"].as_str()?, event["dur"].as_f64()? / 1000.0)))
        .collect();
    spans.sort_by(|left, right| right.1.total_cmp(&left.1));
    println!(
        "wrote {} spans to {file}; open it at https://ui.perfetto.dev",
        spans.len()
    );

    for (name, milliseconds) in spans.iter().take(SLOWEST_SPANS) {
        println!("{milliseconds:>9.2} ms  {name}");
    }

    Ok(())
}

fn tree_line(node: &Value) -> String {
    let field = |key: &str| node.get(key).and_then(Value::as_str).unwrap_or_default();
    let mut line = format!(
        "{} #{}",
        field("type"),
        node.get("id").and_then(Value::as_i64).unwrap_or_default()
    );

    if !field("identifier").is_empty() {
        line.push_str(&format!(" {}", field("identifier")));
    }

    for key in ["label", "text"] {
        if !field(key).is_empty() {
            line.push_str(&format!(" {key}={:?}", field(key)));
        }
    }

    line
}

fn print_tree(node: &Value, depth: usize) {
    println!("{}{}", "  ".repeat(depth), tree_line(node));

    for child in node
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        print_tree(child, depth + 1);
    }

    if node.get("truncated").and_then(Value::as_bool) == Some(true) {
        println!("{}…", "  ".repeat(depth + 1));
    }
}

fn tree(dev: &Dev, rest: &[String]) -> Result<(), String> {
    let root = rest
        .iter()
        .find_map(|argument| argument.parse::<i64>().ok());
    let text = dev.json("POST", "/tree", &json!({ "root": root }))?;
    let reply: Value = serde_json::from_str(&text)
        .map_err(|error| format!("Failed to read the view tree: {error}: {text}"))?;

    if rest.iter().any(|argument| argument == "--json") {
        println!(
            "{}",
            serde_json::to_string_pretty(&reply).unwrap_or_default()
        );
    } else {
        print_tree(&reply, 0);
    }

    Ok(())
}

fn screen_line(node: &Value) -> String {
    let prop = |key: &str| node["props"][key].as_str().unwrap_or_default();
    let mut line = format!(
        "{} #{}",
        node["kind"].as_str().unwrap_or_default(),
        node["id"].as_i64().unwrap_or_default()
    );

    if !prop("accessibilityId").is_empty() {
        line.push_str(&format!(" {}", prop("accessibilityId")));
    }

    for (key, name) in [
        ("accessibilityLabel", "label"),
        ("text", "text"),
        ("uri", "uri"),
    ] {
        if !prop(key).is_empty() {
            line.push_str(&format!(" {name}={:?}", prop(key)));
        }
    }

    line
}

fn print_screen(node: &Value, depth: usize) {
    println!("{}{}", "  ".repeat(depth), screen_line(node));

    for child in node["children"].as_array().into_iter().flatten() {
        print_screen(child, depth + 1);
    }
}

fn screen(dev: &Dev, rest: &[String]) -> Result<(), String> {
    let text = dev.json("POST", "/screen", &json!({}))?;
    let reply: Value = serde_json::from_str(&text)
        .map_err(|error| format!("Failed to read the screen: {error}: {text}"))?;

    if let Some(error) = reply["error"].as_str() {
        return Err(error.to_owned());
    }

    if rest.iter().any(|argument| argument == "--json") {
        println!("{reply}");
    } else {
        print_screen(&reply, 0);
    }

    Ok(())
}

fn host_log(dev: &Dev, action: &str) -> Result<(), String> {
    match action {
        "start" | "stop" => {
            let page = host_page(
                dev,
                &json!({ "recording": action == "start", "after": u64::MAX }),
            )?;
            println!("recording: {}", page["recording"]);
        }
        "clear" => {
            host_page(dev, &json!({ "clear": true, "after": u64::MAX }))?;
        }
        "list" => {
            for call in host_page(dev, &json!({ "after": 0 }))?["calls"]
                .as_array()
                .into_iter()
                .flatten()
            {
                println!("{call}");
            }
        }
        _ => {
            host_page(dev, &json!({ "recording": true, "after": u64::MAX }))?;
            let mut from = 0;

            loop {
                for call in host_page(dev, &json!({ "after": from }))?["calls"]
                    .as_array()
                    .into_iter()
                    .flatten()
                {
                    from = from.max(call["id"].as_u64().unwrap_or(from));
                    println!("{call}");
                }

                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        }
    }

    Ok(())
}
