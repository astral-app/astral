use std::path::Path;
use std::time::Instant;

use astral_core::lua::host as lua_host;
use astral_core::support::enums::Event;

use crate::support::{developer_settings, on, start_host};

const EMPTY_RUNS: usize = 21;
const SUBSCRIBER_CHECKS: usize = 200_000;
const FRAME_RUNS: usize = 20_000;
const LAUNCHES: usize = 6;

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("directory");
    for entry in std::fs::read_dir(from).expect("read").flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

fn write_empty_plugin(plugins: &Path) {
    let folder = plugins.join("zz-empty");
    std::fs::create_dir_all(&folder).expect("empty plugin");
    std::fs::write(
        folder.join("manifest.toml"),
        "id = 'astral.zz-empty'\nname = 'Empty'\nversion = '1.0'\nmain = 'main.lua'\n",
    )
    .expect("manifest");
    std::fs::write(folder.join("main.lua"), "").expect("main");
}

fn identifiers(plugins: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(plugins)
        .expect("plugins")
        .flatten()
        .filter_map(|entry| {
            let text = std::fs::read_to_string(entry.path().join("manifest.toml")).ok()?;
            let table: toml::Table = text.parse().ok()?;
            table.get("id")?.as_str().map(str::to_owned)
        })
        .collect();
    found.sort();
    found
}

fn message_frame() -> String {
    let embed = r#"{"type":"rich","title":"A linked page","description":"A paragraph of preview text that Discord unfurled from the link.","url":"https://example.com/page","thumbnail":{"url":"https://example.com/a.png","width":400,"height":300}}"#;
    format!(
        r#"{{"op":0,"s":42,"t":"MESSAGE_CREATE","d":{{"type":0,"tts":false,"timestamp":"2026-12-19T12:00:00.000000+00:00","pinned":false,"nonce":"1450000000000000000","mentions":[],"mention_roles":[],"mention_everyone":false,"member":{{"roles":["300000000000000001"],"joined_at":"2025-01-01T00:00:00.000000+00:00","flags":0}},"id":"200000000000000017","flags":0,"embeds":[{embed},{embed},{embed}],"edited_timestamp":null,"content":"check this out https://example.com/page","components":[],"channel_id":"200000000000000002","author":{{"username":"someone","public_flags":0,"id":"200000000000000003","global_name":"Someone","discriminator":"0","avatar":"0123456789abcdef0123456789abcdef"}},"attachments":[],"guild_id":"200000000000000005"}}}}"#
    )
}

fn frame_nanos(mut run: impl FnMut() -> bool) -> u128 {
    let begun = Instant::now();
    let kept = (0..FRAME_RUNS).filter(|_| run()).count();
    std::hint::black_box(kept);
    begun.elapsed().as_nanos() / FRAME_RUNS as u128
}

fn scanned_subscribers(event: Event) -> bool {
    let _held = lua_host::lock();

    lua_host::plugins().into_iter().any(|plugin| {
        let plugin = unsafe { &*plugin };
        plugin.running()
            && plugin
                .event_callbacks
                .values()
                .any(|callback| callback.event == event)
    })
}

fn subscriber_check_nanos(event: Event, check: fn(Event) -> bool) -> u128 {
    let begun = Instant::now();
    let found = (0..SUBSCRIBER_CHECKS)
        .filter(|_| check(std::hint::black_box(event)))
        .count();
    std::hint::black_box(found);
    begun.elapsed().as_nanos() / SUBSCRIBER_CHECKS as u128
}

fn start_micros(identifier: &str) -> u128 {
    lua_host::set_enabled(identifier, false);
    let begun = Instant::now();
    lua_host::set_enabled(identifier, true);
    begun.elapsed().as_micros()
}

#[test]
#[ignore = "benchmark: whizzler test --release -p astral-core --test core plugin_start_costs -- --ignored --nocapture"]
fn plugin_start_costs() {
    let root = std::env::temp_dir().join(format!("astral-start-costs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let plugins = root.join("plugins");
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/addons/plugins"),
        &plugins,
    );
    write_empty_plugin(&plugins);
    lua_host::set_platform(None);
    lua_host::start(
        vec![plugins.to_string_lossy().into_owned()],
        developer_settings(&root),
        false,
        lua_host::Config {
            storage_path: root.join("storage.sqlite").to_string_lossy().into_owned(),
            ..lua_host::Config::default()
        },
    );

    let mut costs: Vec<(u128, String)> = identifiers(&plugins)
        .into_iter()
        .map(|identifier| (start_micros(&identifier), identifier))
        .collect();
    costs.sort();
    let mut empty: Vec<u128> = (0..EMPTY_RUNS)
        .map(|_| start_micros("astral.zz-empty"))
        .collect();
    empty.sort();

    lua_host::pause();
    let begun = Instant::now();
    let resumed = lua_host::resume();
    let launch = begun.elapsed().as_micros();

    for (micros, identifier) in costs.iter().rev().take(10) {
        println!("{micros:>8} us  {identifier}");
    }
    println!(
        "{} plugins: total {} us, median {} us; an empty plugin takes {} us",
        costs.len(),
        costs.iter().map(|cost| cost.0).sum::<u128>(),
        costs[costs.len() / 2].0,
        empty[EMPTY_RUNS / 2]
    );
    println!("starting all {resumed} together, as at launch: {launch} us");

    for event in [Event::ShareReceive, Event::MessageCreate, Event::Gateway] {
        println!(
            "checking for {} subscribers: {} ns, {} ns scanning every plugin",
            event.value(),
            subscriber_check_nanos(event, lua_host::events::subscribed),
            subscriber_check_nanos(event, scanned_subscribers)
        );
    }

    let frame = message_frame();
    let through_hook = || {
        frame_nanos(|| {
            lua_host::events::process_gateway_message(std::hint::black_box(frame.as_bytes()))
                .is_some()
        })
    };
    let running = through_hook();
    lua_host::pause();
    let paused = through_hook();
    println!(
        "a {} byte MESSAGE_CREATE: {running} ns through the gateway hook with the catalog's subscribers, {paused} ns with no plugin running, {} ns to parse it whole",
        frame.len(),
        frame_nanos(|| {
            serde_json::from_str::<serde_json::Value>(std::hint::black_box(&frame)).is_ok()
        })
    );

    lua_host::stop();
    let _ = std::fs::remove_dir_all(&root);
}

fn compile_mains(plugins: &Path) {
    for entry in std::fs::read_dir(plugins).expect("plugins").flatten() {
        let folder = entry.path();
        let Ok(manifest) = std::fs::read_to_string(folder.join("manifest.toml")) else {
            continue;
        };
        let table: toml::Table = manifest.parse().expect("manifest");
        let identifier = table["id"].as_str().expect("id");
        let source = std::fs::read(folder.join("main.lua")).unwrap_or_default();

        if let Ok(bytecode) = astral_pluto::compile_optimized(&source, &format!("={identifier}")) {
            std::fs::write(folder.join("main.luac"), bytecode).expect("bytecode");
        }
    }
}

#[test]
#[ignore = "benchmark: whizzler test --release -p astral-core --test core launch_costs -- --ignored --nocapture"]
fn launch_costs() {
    let root = std::env::temp_dir().join(format!("astral-launch-costs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let plugins = root.join("plugins");
    copy_tree(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/addons/plugins"),
        &plugins,
    );
    compile_mains(&plugins);
    on("verifySignature", |_| serde_json::json!(true));

    let settings = developer_settings(&root);
    let launches: Vec<u128> = (0..LAUNCHES)
        .map(|_| {
            let begun = Instant::now();
            start_host(&root, settings, None);
            let launch = begun.elapsed().as_micros();
            lua_host::stop();
            launch
        })
        .collect();
    println!(
        "launching with compiled plugins: {} us, then {:?} us in the same process",
        launches[0],
        &launches[1..]
    );
    let _ = std::fs::remove_dir_all(&root);
}
