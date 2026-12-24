use std::time::{SystemTime, UNIX_EPOCH};

use toml::Value;

use crate::repo;

const USAGE: &str = "usage: astral toolchain bump [--date <YYYY-MM-DD>]";

const TOOLCHAIN_FILE: &str = "rust-toolchain.toml";

const RECORDS_FOLDER: &str = "docs/";

const CHANNEL_PREFIX: &str = "nightly-";

const SEARCH_DAYS: i64 = 14;

const SECONDS_PER_DAY: u64 = 86_400;

const HOSTS: [&str; 2] = ["x86_64-unknown-linux-gnu", "aarch64-apple-darwin"];

const EXTRA_COMPONENTS: [&str; 1] = ["miri"];

const ANY_TARGET: &str = "*";

const MANIFEST_URL: &str = "https://static.rust-lang.org/dist";

const DAYS_PER_ERA: i64 = 146_097;

const UNIX_EPOCH_DAYS_FROM_CIVIL: i64 = 719_468;

pub fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("bump") => bump(&args[1..]),
        _ => Err(USAGE.into()),
    }
}

pub struct Toolchain {
    channel: String,
    components: Vec<String>,
    targets: Vec<String>,
}

fn bump(args: &[String]) -> Result<(), String> {
    let requested = match args {
        [] => None,
        [flag, date] if flag == "--date" => Some(date.clone()),
        _ => return Err(USAGE.into()),
    };

    let toolchain = read_toolchain()?;
    let current = toolchain
        .channel
        .strip_prefix(CHANNEL_PREFIX)
        .ok_or_else(|| format!("{TOOLCHAIN_FILE} does not pin a dated nightly"))?
        .to_owned();
    let candidates = requested.map_or_else(recent_dates, |date| vec![date]);

    let Some(chosen) = candidates
        .into_iter()
        .filter(|date| *date > current)
        .find(|date| usable(date, &toolchain))
    else {
        println!("{} is already the newest usable nightly", toolchain.channel);
        return Ok(());
    };

    let next = format!("{CHANNEL_PREFIX}{chosen}");
    let changed = replace_everywhere(&toolchain.channel, &next)?;
    println!("{} -> {next} in {} files", toolchain.channel, changed.len());

    for file in changed {
        println!("  {file}");
    }

    Ok(())
}

fn read_toolchain() -> Result<Toolchain, String> {
    let text = repo::read(&repo::path(&[TOOLCHAIN_FILE]))?;
    let document: Value =
        toml::from_str(&text).map_err(|error| format!("{TOOLCHAIN_FILE}: {error}"))?;
    let section = document
        .get("toolchain")
        .ok_or_else(|| format!("{TOOLCHAIN_FILE} has no [toolchain]"))?;

    let strings = |key: &str| -> Vec<String> {
        section
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    };

    Ok(Toolchain {
        channel: section
            .get("channel")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        components: strings("components"),
        targets: strings("targets"),
    })
}

fn recent_dates() -> Vec<String> {
    let today = (SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
        / SECONDS_PER_DAY) as i64;

    (0..SEARCH_DAYS)
        .map(|back| civil_date(today - back))
        .collect()
}

pub fn civil_date(days_since_epoch: i64) -> String {
    let shifted = days_since_epoch + UNIX_EPOCH_DAYS_FROM_CIVIL;
    let era = shifted.div_euclid(DAYS_PER_ERA);
    let day_of_era = shifted.rem_euclid(DAYS_PER_ERA);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;

    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };

    let year = year_of_era + era * 400 + i64::from(month <= 2);

    format!("{year:04}-{month:02}-{day:02}")
}

fn usable(date: &str, toolchain: &Toolchain) -> bool {
    match manifest(date) {
        Ok(manifest) => {
            let missing = missing_parts(&manifest, toolchain);

            if !missing.is_empty() {
                eprintln!("{CHANNEL_PREFIX}{date} lacks {}", missing.join(", "));
            }

            missing.is_empty()
        }
        Err(error) => {
            eprintln!("{CHANNEL_PREFIX}{date}: {error}");
            false
        }
    }
}

fn manifest(date: &str) -> Result<Value, String> {
    let text = ureq::get(&format!("{MANIFEST_URL}/{date}/channel-rust-nightly.toml"))
        .call()
        .map_err(|error| error.to_string())?
        .into_body()
        .into_with_config()
        .limit(u64::MAX)
        .read_to_string()
        .map_err(|error| error.to_string())?;

    toml::from_str(&text).map_err(|error| error.to_string())
}

pub fn missing_parts(manifest: &Value, toolchain: &Toolchain) -> Vec<String> {
    let components = toolchain
        .components
        .iter()
        .map(String::as_str)
        .chain(EXTRA_COMPONENTS);
    let mut missing = Vec::new();

    for component in components {
        let package = renamed(manifest, component);

        for host in HOSTS {
            if !available(manifest, &package, host) && !available(manifest, &package, ANY_TARGET) {
                missing.push(format!("{component} on {host}"));
            }
        }
    }

    for target in &toolchain.targets {
        if !available(manifest, "rust-std", target) {
            missing.push(format!("rust-std for {target}"));
        }
    }

    missing
}

fn renamed(manifest: &Value, component: &str) -> String {
    manifest
        .get("renames")
        .and_then(|renames| renames.get(component))
        .and_then(|rename| rename.get("to"))
        .and_then(Value::as_str)
        .unwrap_or(component)
        .to_owned()
}

fn available(manifest: &Value, package: &str, target: &str) -> bool {
    manifest
        .get("pkg")
        .and_then(|packages| packages.get(package))
        .and_then(|entry| entry.get("target"))
        .and_then(|targets| targets.get(target))
        .and_then(|entry| entry.get("available"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn replace_everywhere(old: &str, new: &str) -> Result<Vec<String>, String> {
    let mut changed = Vec::new();

    for file in repo::tracked_files(&[])?
        .into_iter()
        .filter(|file| !file.starts_with(RECORDS_FOLDER))
    {
        let path = repo::path(&[&file]);

        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };

        if !text.contains(old) {
            continue;
        }

        std::fs::write(&path, text.replace(old, new))
            .map_err(|error| format!("Failed to write {file}: {error}"))?;
        changed.push(file);
    }

    Ok(changed)
}

impl Toolchain {
    pub fn new(channel: &str, components: &[&str], targets: &[&str]) -> Self {
        let owned = |items: &[&str]| items.iter().map(|item| (*item).to_owned()).collect();

        Self {
            channel: channel.to_owned(),
            components: owned(components),
            targets: owned(targets),
        }
    }
}
