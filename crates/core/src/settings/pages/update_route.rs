use std::path::Path;

use serde_json::{Value, json};

use super::sideload::{RELEASES, url_encode};
use super::string;

const REPOSITORY: &str = "https://github.com/astral-app/astral";
const PACKAGE: &str = "app.astral.ios";

struct AndroidBuild {
    name: &'static str,
    package: &'static str,
    title: &'static str,
    file: &'static str,
}

const ANDROID_BUILDS: [AndroidBuild; 3] = [
    AndroidBuild {
        name: "full",
        package: "com.discord",
        title: "astral",
        file: "astral.apks",
    },
    AndroidBuild {
        name: "slim",
        package: "com.discord",
        title: "astral",
        file: "astral-slim.apks",
    },
    AndroidBuild {
        name: "module",
        package: "app.astral.android",
        title: "astral module",
        file: "astral-module.apk",
    },
];

#[optimize(size)]
fn obtainium_link(build: &AndroidBuild) -> String {
    let settings = json!({
        "apkFilterRegEx": format!("^{}$", build.file.replace('.', "\\.")),
        "includePrereleases": true,
        "fallbackToOlderReleases": true,
        "sortMethodChoice": "date",
    });
    let app = json!({
        "id": build.package,
        "url": REPOSITORY,
        "author": "astral",
        "name": build.title,
        "additionalSettings": settings.to_string(),
    });

    format!("obtainium://app/{}", url_encode(&app.to_string()))
}

#[optimize(size)]
fn package_links(version: &str, roothide: bool) -> Vec<String> {
    let suffix = if roothide { "-roothide" } else { "" };

    vec![
        format!("sileo://package/{PACKAGE}"),
        format!("zbra://packages/{PACKAGE}"),
        format!("{RELEASES}/download/v{version}/astral-{version}{suffix}.deb"),
    ]
}

#[optimize(size)]
fn android_links(version: &str, build: &str) -> Vec<String> {
    match ANDROID_BUILDS.iter().find(|known| known.name == build) {
        Some(build) => vec![
            obtainium_link(build),
            format!("{RELEASES}/download/v{version}/{}", build.file),
        ],
        None => vec![format!("{RELEASES}/tag/v{version}")],
    }
}

#[optimize(size)]
fn came_from_a_package(facts: &Value) -> bool {
    let (image, bundle) = (string(facts, "imagePath"), string(facts, "bundlePath"));

    bundle.is_empty() || !Path::new(&image).starts_with(&bundle)
}

#[optimize(size)]
pub fn update_links(version: &str, install: &Value, facts: &Value) -> Option<Vec<String>> {
    let flag = |object: &Value, key: &str| object[key].as_bool().unwrap_or(false);

    if flag(install, "android") {
        return Some(android_links(version, &string(&facts["install"], "build")));
    }

    let jailbreak = string(install, "jailbreak");

    if jailbreak.is_empty() || flag(install, "liveContainer") || !came_from_a_package(facts) {
        return None;
    }

    Some(package_links(
        version,
        flag(facts, "roothide") || jailbreak.contains("roothide"),
    ))
}
