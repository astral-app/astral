use std::collections::BTreeMap;
use std::io::Read;

use astral_start::objc_calls::{
    Aliases, INDEX, Index, SOURCES, calls, learn_aliases, learn_methods,
};

use astral_tools_build::repo;

const BINDINGS_VERSION: &str = "0.3.2";

const FRAMEWORKS: [&str; 28] = [
    "accessibility",
    "authentication-services",
    "av-foundation",
    "av-kit",
    "av-routing",
    "avf-audio",
    "background-tasks",
    "core-foundation",
    "core-graphics",
    "core-haptics",
    "core-image",
    "core-location",
    "core-media",
    "core-motion",
    "core-text",
    "foundation",
    "intents",
    "metric-kit",
    "natural-language",
    "photos",
    "photos-ui",
    "quartz-core",
    "quick-look",
    "safari-services",
    "speech",
    "ui-kit",
    "uniform-type-identifiers",
    "user-notifications",
];

const MORE_FRAMEWORKS: [&str; 2] = ["vision", "web-kit"];

fn bindings(framework: &str) -> Result<Vec<String>, String> {
    let name = format!("objc2-{framework}");
    let url = format!("https://static.crates.io/crates/{name}/{name}-{BINDINGS_VERSION}.crate");
    let packed = ureq::get(&url)
        .call()
        .map_err(|error| format!("{url}: {error}"))?
        .into_body()
        .into_reader();
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(packed));
    let mut sources = Vec::new();

    for entry in archive.entries().map_err(|error| error.to_string())? {
        let mut entry = entry.map_err(|error| error.to_string())?;
        let is_source = entry
            .path()
            .is_ok_and(|path| path.extension().is_some_and(|kind| kind == "rs"));

        if is_source {
            let mut text = String::new();
            entry
                .read_to_string(&mut text)
                .map_err(|error| format!("{name}: {error}"))?;
            sources.push(text);
        }
    }

    Ok(sources)
}

/// Rebuilds the list of selectors the app sends from objc2's bindings.
pub fn run(_arguments: &[String]) -> Result<(), String> {
    let mut sources = Vec::new();

    for framework in FRAMEWORKS.iter().chain(&MORE_FRAMEWORKS) {
        sources.extend(bindings(framework)?);
    }

    let mut aliases = Aliases::new();
    let mut methods = BTreeMap::new();

    for source in &sources {
        learn_aliases(source, &mut aliases);
    }

    for source in &sources {
        learn_methods(source, &aliases, &mut methods);
    }

    let mut index = Index::default();

    for file in repo::tracked_files(&[SOURCES])? {
        for call in calls(&repo::read(&repo::path(&[&file]))?) {
            if let Some(declared) = methods.get(&call.selector) {
                index.public.insert(call.selector, declared.clone());
            } else {
                index.private.insert(call.selector);
            }
        }
    }

    let text = toml::to_string_pretty(&index).map_err(|error| error.to_string())?;
    std::fs::write(repo::path(&[INDEX]), text).map_err(|error| format!("{INDEX}: {error}"))?;
    println!(
        "{INDEX}: {} selectors from Apple's API, {} private",
        index.public.len(),
        index.private.len()
    );
    Ok(())
}
