use std::path::Path;

use astral_devices::vphone::capture_while;
use astral_devices::vphone_client::Client;
use astral_phone::SCREENS;
use astral_tools_checks::studio_screens::{changes, commit, committed, sanitized};

use crate::e2e::{self, Device};
use crate::flags::Flags;
use crate::repo;
use crate::studio_phone::Look;

const STEPS: [&str; 3] = ["packages", "e2e", "captures"];
const WORK: [&str; 3] = ["target", "studio", "refresh"];

pub fn capture_order() -> Vec<&'static str> {
    let mut order: Vec<&'static str> = Vec::new();

    for screen in SCREENS {
        if !order.contains(&screen.capture) {
            order.push(screen.capture);
        }
    }

    order
}

fn refresh(client: &Client, name: &str, scenario: &Path, write: bool) -> Result<(), String> {
    let directory = repo::path(&WORK).join(name);
    let _ = std::fs::remove_dir_all(&directory);

    capture_while(client, &directory, || {
        e2e::play(Device::Vphone, &Look::default(), scenario, &mut |_, _| {
            Ok(())
        })
    })?;

    let fresh = sanitized(&directory)?;

    match committed(name) {
        Some(old) => {
            let found = changes(&old, &fresh);

            if found.is_empty() {
                println!("{name}: no Discord UI changes");
            }

            for line in found {
                println!("{name}: {line}");
            }
        }
        None => println!("{name}: no committed capture yet"),
    }

    if write {
        println!("{name}: wrote {}", commit(name, &fresh)?.display());
    }

    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("studio refresh")
        .boolean("write")
        .string("only", "")
        .parse(arguments)?;
    let only = flags.get("only");
    let client = Client::new()?;
    let mut missing = Vec::new();

    for name in capture_order() {
        if !only.is_empty() && only != name {
            continue;
        }

        let scenario = repo::path(&STEPS).join(format!("{name}.toml"));

        if !scenario.exists() {
            missing.push(name);
            continue;
        }

        refresh(&client, name, &scenario, flags.flag("write"))?;
    }

    if !missing.is_empty() {
        println!(
            "no recorded steps for {}; record each with whizzler astral e2e record packages/e2e/captures/<name>.toml",
            missing.join(", ")
        );
    }

    Ok(())
}
