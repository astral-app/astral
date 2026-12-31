use toml::Value;

use crate::repo;

const USAGE: &str = "usage: astral toolchain bump [--date <YYYY-MM-DD>]";

const TOOLCHAIN_FILE: &str = "rust-toolchain.toml";

const SUPPORT_FILE: &str = "crates/tools-build/whizzler.toml";

const RECORDS_FOLDER: &str = "docs/";

const CHANNEL_PREFIX: &str = "nightly-";

const HOSTS: [&str; 2] = ["x86_64-unknown-linux-gnu", "aarch64-apple-darwin"];

const EXTRA_COMPONENTS: [&str; 1] = ["miri"];

const ANY_TARGET: &str = "*";

const MANIFEST_URL: &str = "https://static.rust-lang.org/dist";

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
        [flag, date] if flag == "--date" => Some(date.as_str()),
        _ => return Err(USAGE.into()),
    };

    let toolchain = read_toolchain()?;

    if !toolchain.channel.starts_with(CHANNEL_PREFIX) {
        return Err(format!("{TOOLCHAIN_FILE} does not pin a dated nightly"));
    }

    let Some(next) = candidates(&supported_toolchains()?, &toolchain.channel, requested)?
        .into_iter()
        .find(|channel| usable(channel, &toolchain))
    else {
        println!(
            "staying on {}: Whizzler supports no newer usable nightly",
            toolchain.channel
        );
        return Ok(());
    };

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

pub fn supported_toolchains() -> Result<Vec<String>, String> {
    let text = repo::read(&repo::path(&[SUPPORT_FILE]))?;
    let document: Value =
        toml::from_str(&text).map_err(|error| format!("{SUPPORT_FILE}: {error}"))?;

    Ok(document
        .get("toolchains")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{SUPPORT_FILE} lists no toolchains"))?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect())
}

pub fn candidates(
    supported: &[String],
    current: &str,
    requested: Option<&str>,
) -> Result<Vec<String>, String> {
    let mut nightlies: Vec<String> = supported
        .iter()
        .filter(|channel| channel.starts_with(CHANNEL_PREFIX))
        .cloned()
        .collect();
    nightlies.sort_unstable_by(|left, right| right.cmp(left));

    if let Some(date) = requested {
        let channel = format!("{CHANNEL_PREFIX}{date}");

        if !nightlies.contains(&channel) {
            return Err(format!(
                "Whizzler does not support {channel}; {SUPPORT_FILE} lists what it supports"
            ));
        }

        nightlies = vec![channel];
    }

    Ok(nightlies
        .into_iter()
        .take_while(|channel| channel != current)
        .collect())
}

fn usable(channel: &str, toolchain: &Toolchain) -> bool {
    match manifest(channel.trim_start_matches(CHANNEL_PREFIX)) {
        Ok(manifest) => {
            let missing = missing_parts(&manifest, toolchain);

            if !missing.is_empty() {
                eprintln!("{channel} lacks {}", missing.join(", "));
            }

            missing.is_empty()
        }
        Err(error) => {
            eprintln!("{channel}: {error}");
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
        .filter(|file| !file.starts_with(RECORDS_FOLDER) && file != SUPPORT_FILE)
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
