use std::path::Path;
use std::time::Instant;

use astral_core::lua::host as lua_host;

use crate::support::developer_settings;

const EMPTY_RUNS: usize = 21;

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

fn start_micros(identifier: &str) -> u128 {
    lua_host::set_enabled(identifier, false);
    let begun = Instant::now();
    lua_host::set_enabled(identifier, true);
    begun.elapsed().as_micros()
}

#[test]
#[ignore = "benchmark: cargo test --release -p astral-core --test core plugin_start_costs -- --ignored --nocapture"]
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

    lua_host::stop();
    let _ = std::fs::remove_dir_all(&root);
}
