use std::path::Path;

use astral_phone::hunt::effect::Search;
use serde_json::json;

use crate::fast_clock;
use crate::hunt::{add_screens, copy_all, id_in, phone_at};

const SEED: u64 = 1;
const MOST_SECONDS: f64 = 60.0;

/// `ADDON=folder cargo nextest run -p astral-phone --test phone what_it_does -- --ignored --nocapture`
#[test]
#[ignore = "looks for the effect of a released addon for up to a minute"]
fn what_it_does() {
    let name = std::env::var("ADDON").expect("ADDON names a plugin folder");
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/addons/plugins")
        .join(&name);
    let id = id_in(&source);
    let (mut simulator, root) = phone_at(
        (fast_clock::real_seconds() * 1000.0).round(),
        fast_clock::answer,
        &name,
        |folder| copy_all(&source, folder),
    );
    add_screens(&mut simulator);
    let begun = fast_clock::real_seconds();
    let mut search = Search::begin(&mut simulator, &id, SEED).expect("a search");

    while fast_clock::real_seconds() - begun < MOST_SECONDS && !search.report().done {
        search.step(&mut simulator);
    }

    println!(
        "REPORT {name} {} s {}",
        (fast_clock::real_seconds() - begun).round(),
        json!(search.report())
    );
    let _ = std::fs::remove_dir_all(root);
}
