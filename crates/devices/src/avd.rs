use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use regex::Regex;

use crate::adb;
use crate::android;
use astral_tools_build::flags::{Flags, environment};
use astral_tools_build::repo::{self, strings};

const USAGE: &str = "usage: astral avd <command>
  boot [--name <avd>]            start the emulator headless and wait until it is ready (refuses while the vphone runs)
  stop                           shut the emulator down
  status                         Discord version, launch client, module state and astral's dev status
  discord --apk <APK>...         install Discord's base APK and splits, keeping its data
  check [--channel stable]       build the slim patched APKs, install them over a sideloaded Discord and check that Phoenix renders
  deploy                         build the astral module, install and enable it, relaunch Discord on Phoenix
  swap                           rebuild only libastral.so, replace the installed copies and relaunch Discord
  launch                         relaunch Discord and wait for Phoenix
  screenshot <file.png>          save the screen
  open <target>                  open a Discord link: user <id>, channel <guild> <channel> [message], dm [channel], settings [section] or a URL
  tap <text|id|label>            tap the first view whose text, resource id or content description matches
  settings [row]                 open Discord's Settings, then optionally an astral row (general, plugins, design…)
  logs [--since <seconds>]       astral's logcat lines";

const NOTIFICATIONS_PERMISSION: &str = "android.permission.POST_NOTIFICATIONS";
const DISCORD: &str = "com.discord";
const ACTIVITY: &str = "nativeapp.MainActivity";
const VECTOR: &str = "sh /data/adb/modules/zygisk_vector/cli";
const MODULE: &str = "app.astral.android";
const PHOENIX_PREFERENCE: &str = "/data/data/com.discord/shared_prefs/discord_fat_client.xml";

pub fn sdk() -> PathBuf {
    let configured = environment("ANDROID_HOME");

    if configured.is_empty() {
        PathBuf::from(environment("HOME")).join("Library/Android/sdk")
    } else {
        PathBuf::from(configured)
    }
}

fn shell(command: &str) -> Result<String, String> {
    adb::open("")?.shell(command)
}

fn root(command: &str) -> Result<String, String> {
    adb::open("")?.root_shell(command)
}

fn booted() -> bool {
    adb::open("").is_ok_and(|device| device.property("sys.boot_completed") == "1")
}

fn prepare_screen() -> Result<(), String> {
    for command in [
        "svc power stayon true",
        "settings put system screen_off_timeout 2147483647",
        "input keyevent KEYCODE_WAKEUP",
        "wm dismiss-keyguard",
    ] {
        shell(command)?;
    }

    Ok(())
}

fn boot(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("avd boot").string("name", "").parse(arguments)?;

    if crate::host::process_running("vphone-cli boot") {
        return Err("the vphone is running; stop it first (vphone-cli vm stop vphone): the Mac cannot run both".into());
    }

    if booted() {
        println!("the emulator is already running");
        return prepare_screen();
    }

    let emulator = sdk().join("emulator/emulator");
    let mut name = flags.get("name");

    if name.is_empty() {
        name = environment("ASTRAL_AVD");
    }

    if name.is_empty() {
        name = repo::output(
            &repo::path(&[]),
            &repo::text(&emulator),
            &strings(&["-list-avds"]),
        )?
        .split_whitespace()
        .next()
        .map(str::to_owned)
        .ok_or("no AVD exists; create one with the Android SDK first")?;
    }

    let log = PathBuf::from(environment("HOME")).join(".cache/astral/avd.log");
    std::fs::create_dir_all(log.parent().unwrap_or(std::path::Path::new("/")))
        .map_err(|error| error.to_string())?;
    let file = std::fs::File::create(&log).map_err(|error| error.to_string())?;
    use std::os::unix::process::CommandExt;
    Command::new(&emulator)
        .args(["-avd", &name, "-no-snapshot-save", "-no-boot-anim"])
        .stdout(file.try_clone().map_err(|error| error.to_string())?)
        .stderr(file)
        .process_group(0)
        .spawn()
        .map_err(|error| error.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(240);

    while !booted() {
        if Instant::now() > deadline {
            return Err(format!(
                "the emulator did not finish booting in 4 minutes; read {}",
                log.display()
            ));
        }

        std::thread::sleep(Duration::from_secs(3));
    }

    let _ = adb::open("").and_then(|device| device.restart_as_root());
    std::thread::sleep(Duration::from_secs(2));
    prepare_screen()?;
    println!("{name} booted; log in {}", log.display());

    Ok(())
}

fn top_activity() -> String {
    shell("dumpsys activity activities")
        .unwrap_or_default()
        .lines()
        .find(|line| line.contains("topResumedActivity"))
        .unwrap_or_default()
        .to_owned()
}

fn launch() -> Result<(), String> {
    let _ = shell(&format!("am force-stop {DISCORD}"));
    std::thread::sleep(Duration::from_secs(1));
    shell(&format!(
        "monkey -p {DISCORD} -c android.intent.category.LAUNCHER 1"
    ))?;
    let deadline = Instant::now() + Duration::from_secs(40);

    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_secs(2));

        if top_activity().contains(ACTIVITY) {
            std::thread::sleep(Duration::from_secs(15));
            println!("Discord runs on Phoenix");
            return Ok(());
        }
    }

    Err(format!(
        "Discord did not open on Phoenix; it shows {}",
        top_activity().trim()
    ))
}

fn status() -> Result<(), String> {
    if !booted() {
        return Err("the emulator is not running; run astral avd boot".into());
    }

    if let Some(line) = shell(&format!("dumpsys package {DISCORD}"))
        .unwrap_or_default()
        .lines()
        .find(|line| line.contains("versionName="))
    {
        println!(
            "Discord {}",
            line.trim().trim_start_matches("versionName=").trim()
        );
    }

    let client = root(&format!("cat {PHOENIX_PREFERENCE}")).unwrap_or_default();

    if let Some(captures) = Regex::new(r#"name="launch_client">([a-z]+)<"#)
        .expect("pattern")
        .captures(&client)
    {
        println!("launch client: {}", &captures[1]);
    }

    for line in root(&format!("{VECTOR} modules ls"))
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains(MODULE))
    {
        println!(
            "module: {}",
            line.split_whitespace().collect::<Vec<_>>().join(" ")
        );
    }

    println!("screen: {}", top_activity().trim());

    Ok(())
}

struct Node {
    package: String,
    text: String,
    resource: String,
    description: String,
    bounds: String,
}

fn unescape(value: &str) -> String {
    value
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#10;", "\n")
        .replace("&amp;", "&")
}

fn nodes() -> Result<Vec<Node>, String> {
    shell("uiautomator dump /sdcard/astral-ui.xml")?;
    let dump = shell("cat /sdcard/astral-ui.xml")?;
    let tag = Regex::new(r"<node\b[^>]*>").expect("pattern");

    let attribute = |node: &str, name: &str| {
        Regex::new(&format!(r#"\b{}="([^"]*)""#, regex::escape(name)))
            .expect("pattern")
            .captures(node)
            .map(|captures| unescape(&captures[1]))
            .unwrap_or_default()
    };

    Ok(tag
        .find_iter(&dump)
        .map(|found| {
            let node = found.as_str();

            Node {
                package: attribute(node, "package"),
                text: attribute(node, "text"),
                resource: attribute(node, "resource-id"),
                description: attribute(node, "content-desc"),
                bounds: attribute(node, "bounds"),
            }
        })
        .collect())
}

fn find(matches: impl Fn(&Node) -> bool) -> Result<Option<Node>, String> {
    Ok(nodes()?.into_iter().find(|node| matches(node)))
}

fn tap_node(node: &Node) -> Result<(), String> {
    let values: Vec<i64> = Regex::new(r"\d+")
        .expect("pattern")
        .find_iter(&node.bounds)
        .filter_map(|value| value.as_str().parse().ok())
        .collect();

    let [left, top, right, bottom] = values.as_slice() else {
        return Err(format!("the view has no usable bounds: {}", node.bounds));
    };

    if right <= left || bottom <= top {
        return Err(format!("the view has no usable bounds: {}", node.bounds));
    }

    shell(&format!(
        "input tap {} {}",
        (left + right) / 2,
        (top + bottom) / 2
    ))?;
    std::thread::sleep(Duration::from_secs(2));

    Ok(())
}

fn tap(target: &str) -> Result<(), String> {
    let node =
        find(|node| node.text == target || node.resource == target || node.description == target)?
            .ok_or_else(|| format!("no view shows {target:?}"))?;

    tap_node(&node)
}

fn settings(row: &str) -> Result<(), String> {
    if !top_activity().contains(ACTIVITY) {
        launch()?;
    }

    for _ in 0..4 {
        if find(|node| node.resource == "settings-phone" || node.text == "Account Settings")?
            .is_some_and(|node| !node.bounds.is_empty())
        {
            break;
        }

        if let Some(profile) = find(|node| node.text == "Settings" && node.resource.is_empty())? {
            tap_node(&profile)?;
            continue;
        }

        if let Some(you) = find(|node| {
            node.resource.starts_with("you-bar") || node.description.contains("User Settings")
        })? {
            tap_node(&you)?;
            continue;
        }

        let _ = shell("input keyevent KEYCODE_BACK");
        std::thread::sleep(Duration::from_secs(2));
    }

    if row.is_empty() {
        Ok(())
    } else {
        tap(&format!("settings.row.astral.{row}"))
    }
}

fn logs(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("avd logs")
        .string("since", "60")
        .parse(arguments)?;
    let seconds: i64 = flags
        .get("since")
        .parse()
        .map_err(|_| "--since takes a number")?;
    let start = repo::output(
        &repo::path(&[]),
        "date",
        &strings(&["-v", &format!("-{seconds}S"), "+%m-%d %H:%M:%S.000"]),
    )?;
    print!(
        "{}",
        shell(&format!(
            "logcat -d -T {} -s 'astral:*'",
            adb::quote(start.trim())
        ))?
    );

    Ok(())
}

fn open(link: &str) -> Result<(), String> {
    let link = link.strip_prefix("discord://-/").map_or_else(
        || link.to_owned(),
        |rest| format!("https://discord.com/{rest}"),
    );
    shell(&format!(
        "am start -a android.intent.action.VIEW -d {} {DISCORD}",
        adb::quote(&link)
    ))?;
    std::thread::sleep(Duration::from_secs(3));

    Ok(())
}

fn install_module(module: &Path) -> Result<(), String> {
    let device = adb::open("")?;

    if device.install(module).is_ok() {
        return Ok(());
    }

    eprintln!("Reinstalling {MODULE}: the installed copy has another signing key.");
    device.uninstall(MODULE)?;

    device.install(module)
}

fn deploy(arguments: &[String]) -> Result<(), String> {
    let mut build = strings(&["build"]);

    if !arguments
        .iter()
        .any(|argument| argument.starts_with("--abi"))
    {
        let abi = adb::open("")
            .map(|device| device.property("ro.product.cpu.abi"))
            .unwrap_or_default();

        if !abi.is_empty() {
            build.extend([String::from("--abi"), abi]);
        }
    }

    build.extend(arguments.iter().cloned());
    android::run(&build)?;
    let module = repo::path(&["apps", "android", "build", "astral", "astral-module.apk"]);
    install_module(&module)?;

    for command in [
        format!("{VECTOR} modules enable {MODULE}"),
        format!("{VECTOR} scope set {MODULE} {DISCORD}/0"),
    ] {
        root(&command)?;
    }

    launch()
}

pub fn failure(log: &str) -> Option<&str> {
    let mut lines = log.lines();

    while let Some(line) = lines.next() {
        if line.contains(&format!("ANR in {DISCORD}"))
            || (line.contains("Fatal signal") && line.contains(DISCORD))
        {
            return Some(line);
        }

        if line.contains("FATAL EXCEPTION")
            && lines
                .next()
                .is_some_and(|process| process.contains(&format!("Process: {DISCORD},")))
        {
            return Some(line);
        }
    }

    None
}

fn check_rendering() -> Result<usize, String> {
    if !top_activity().contains(ACTIVITY) {
        return Err(format!(
            "Discord left Phoenix; it shows {}",
            top_activity().trim()
        ));
    }

    if let Some(line) = failure(&shell("logcat -d")?) {
        return Err(format!("Discord failed after launch: {line}"));
    }

    let labels = nodes()?
        .iter()
        .filter(|node| node.package == DISCORD)
        .filter(|node| !node.text.is_empty() || !node.description.is_empty())
        .count();

    if labels == 0 {
        return Err("Phoenix opened but drew no labelled views".into());
    }

    Ok(labels)
}

fn check(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("avd check")
        .string("channel", "stable")
        .parse(arguments)?;
    let channel = flags.get("channel");
    let directory = repo::path(&["apps", "android", "build", "slim-check"]);
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let checked = check_slim(&channel, &directory);
    let _ = std::fs::remove_dir_all(&directory);

    let (code, labels) = checked?;
    println!(
        "Discord {code} ({channel}) renders on Phoenix from the slim APKs: {labels} labelled views"
    );

    Ok(())
}

fn check_slim(channel: &str, directory: &Path) -> Result<(i64, usize), String> {
    let (code, apks) = android::download_apks(channel, &android::INSTALL_SPLITS, directory)?;
    let mut build = strings(&["build", "--abi", "arm64-v8a", "--slim", "--output"]);
    build.push(repo::text(directory));
    build.extend(apks.iter().map(|apk| repo::text(apk)));
    android::run(&build)?;
    let patched: Vec<PathBuf> = apks
        .iter()
        .filter_map(|apk| apk.file_name())
        .map(|name| directory.join("sideload").join(name))
        .collect();
    let device = adb::open("")?;
    device
        .install_multiple(&patched, "-r -d")
        .map_err(|error| {
            format!("install the slim APKs (a Discord with another signature must be uninstalled first): {error}")
        })?;
    device.shell(&format!("pm grant {DISCORD} {NOTIFICATIONS_PERMISSION}"))?;
    device.shell("logcat -c")?;
    launch()?;

    Ok((code, check_rendering()?))
}

const STAGED_LIBRARY: &str = "/data/local/tmp/libastral.so";

fn installed_libraries() -> Result<Vec<String>, String> {
    let found = root(&format!(
        "find /data/app -path '*/{MODULE}-*/lib/*' -name libastral.so 2>/dev/null; find /data/data/{DISCORD}/code_cache/astral -name libastral.so 2>/dev/null"
    ))?;
    Ok(found
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

fn swap() -> Result<(), String> {
    let started = Instant::now();
    let device = adb::open("")?;
    let library = android::native_library(&device.property("ro.product.cpu.abi"))?;
    let targets = installed_libraries()?;

    if targets.is_empty() {
        return Err(
            "no installed libastral.so on the emulator; run astral avd deploy first".into(),
        );
    }

    device.push(&library, STAGED_LIBRARY)?;
    let _ = shell(&format!("am force-stop {DISCORD}"));

    for target in &targets {
        root(&format!("cat {STAGED_LIBRARY} > {}", adb::quote(target)))?;
    }

    let _ = shell(&format!("rm -f {STAGED_LIBRARY}"));
    println!(
        "replaced {} copies of libastral.so in {:.1}s",
        targets.len(),
        started.elapsed().as_secs_f64()
    );
    launch()
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let rest = arguments.get(1..).unwrap_or_default();

    match (arguments.first().map(String::as_str), rest) {
        (Some("boot"), _) => boot(rest),
        (Some("stop"), _) => adb::open("")?.kill_emulator(),
        (Some("status"), _) => status(),
        (Some("discord"), _) => {
            let inputs = android::apk_inputs(
                &Flags::new("avd discord")
                    .list("apk")
                    .parse(rest)?
                    .all("apk"),
            )?;

            if inputs.is_empty() {
                return Err("pass --apk for the base APK and each split".into());
            }

            adb::open("")?.install_multiple(&inputs, "-r -d")
        }
        (Some("check"), _) => check(rest),
        (Some("deploy"), _) => deploy(rest),
        (Some("swap"), _) => swap(),
        (Some("launch"), _) => launch(),
        (Some("screenshot"), [file]) => {
            let data = adb::open("")?.shell_bytes("screencap -p")?;
            std::fs::write(file, data).map_err(|error| error.to_string())
        }
        (Some("open"), _) => open(&crate::vphone::discord_link(rest)?),
        (Some("tap"), [target]) => tap(target),
        (Some("settings"), _) => settings(rest.first().map_or("", String::as_str)),
        (Some("logs"), _) => logs(rest),
        _ => Err(USAGE.into()),
    }
}
