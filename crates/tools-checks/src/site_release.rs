use serde_json::{Map, Value, json};

const RELEASES: &str = "https://api.github.com/repos/astral-app/astral/releases?per_page=1";

const FEATHER_RELEASES: &str =
    "https://api.github.com/repos/claration/Feather/releases?per_page=10";

const ILOADER_RELEASES: &str = "https://api.github.com/repos/nab138/iloader/releases?per_page=10";

const SIDEINSTALLER_RELEASES: &str =
    "https://api.github.com/repos/FrizzleM/SideInstaller/releases?per_page=10";

const ALTSTORE_SOURCE: &str = "https://cdn.altstore.io/file/altstore/apps.json";
const ALTSTORE: &str = "com.rileytestut.AltStore";
const WITHDRAWN: &str = "do not use";

type FileKind = (&'static str, fn(&str) -> bool);

const FILE_KINDS: [FileKind; 5] = [
    ("ipa", |name| name.ends_with(".ipa")),
    ("deb-roothide", |name| name.ends_with("-roothide.deb")),
    ("deb", is_plain_deb),
    ("apks", |name| name == "astral.apks"),
    ("module", |name| name == "astral-module.apk"),
];

fn is_plain_deb(name: &str) -> bool {
    name.strip_prefix("astral-")
        .and_then(|rest| rest.strip_suffix(".deb"))
        .is_some_and(|version| {
            !version.is_empty()
                && version
                    .chars()
                    .all(|letter| letter.is_ascii_digit() || letter == '.')
        })
}

pub fn snapshot(github: &Value) -> Value {
    let assets = github["assets"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut files = Map::new();

    for (kind, matches) in FILE_KINDS {
        let found = assets
            .iter()
            .find(|asset| asset["name"].as_str().is_some_and(matches));

        if let Some(asset) = found {
            files.insert(
                kind.to_owned(),
                json!({ "url": asset["browser_download_url"], "size": asset["size"] }),
            );
        }
    }

    json!({
        "version": github["tag_name"].as_str().unwrap_or_default().trim_start_matches('v'),
        "published": github["published_at"],
        "files": files,
    })
}

fn github_releases(url: &str) -> Vec<Value> {
    let token = astral_tools_build::flags::environment("GITHUB_TOKEN");
    let mut request = ureq::get(url).header("accept", "application/vnd.github+json");

    if !token.is_empty() {
        request = request.header("authorization", &format!("Bearer {token}"));
    }

    request
        .call()
        .ok()
        .and_then(|response| response.into_body().read_to_string().ok())
        .and_then(|body| serde_json::from_str(&body).ok())
        .unwrap_or_default()
}

pub fn latest() -> Value {
    github_releases(RELEASES)
        .first()
        .map_or(Value::Null, snapshot)
}

fn works(release: &Value) -> bool {
    let name = release["name"].as_str().unwrap_or_default().to_lowercase();

    release["prerelease"] != true && release["draft"] != true && !name.contains(WITHDRAWN)
}

fn working_version(releases: &[Value]) -> Option<String> {
    let release = releases.iter().find(|release| works(release))?;

    Some(
        release["tag_name"]
            .as_str()?
            .trim_start_matches('v')
            .to_owned(),
    )
}

fn altstore_version(source: &Value) -> Option<String> {
    let altstore = source["apps"]
        .as_array()?
        .iter()
        .find(|app| app["bundleIdentifier"] == ALTSTORE)?;

    Some(altstore["versions"][0]["version"].as_str()?.to_owned())
}

fn altstore_source() -> Option<Value> {
    let response = ureq::get(ALTSTORE_SOURCE).call().ok()?;

    serde_json::from_str(&response.into_body().read_to_string().ok()?).ok()
}

pub fn sideload_tools() -> Value {
    json!({
        "altstore": altstore_source().as_ref().and_then(altstore_version),
        "feather": working_version(&github_releases(FEATHER_RELEASES)),
        "iloader": working_version(&github_releases(ILOADER_RELEASES)),
        "sideinstaller": working_version(&github_releases(SIDEINSTALLER_RELEASES)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_keeps_one_file_per_kind_and_drops_the_v() {
        let github = json!({
            "tag_name": "v0.32.0",
            "published_at": "2026-12-20T10:00:00Z",
            "assets": [
                { "name": "astral-0.32.0.ipa", "size": 1, "browser_download_url": "https://x/ipa" },
                { "name": "astral-0.32.0-roothide.deb", "size": 2, "browser_download_url": "https://x/roothide" },
                { "name": "astral-0.32.0.deb", "size": 3, "browser_download_url": "https://x/deb" },
                { "name": "astral.apks", "size": 4, "browser_download_url": "https://x/apks" },
                { "name": "astral-module.apk", "size": 5, "browser_download_url": "https://x/module" },
                { "name": "checksums.txt", "size": 6, "browser_download_url": "https://x/sums" },
            ],
        });

        assert_eq!(
            snapshot(&github),
            json!({
                "version": "0.32.0",
                "published": "2026-12-20T10:00:00Z",
                "files": {
                    "ipa": { "url": "https://x/ipa", "size": 1 },
                    "deb-roothide": { "url": "https://x/roothide", "size": 2 },
                    "deb": { "url": "https://x/deb", "size": 3 },
                    "apks": { "url": "https://x/apks", "size": 4 },
                    "module": { "url": "https://x/module", "size": 5 },
                },
            })
        );
    }

    #[test]
    fn a_tools_version_skips_withdrawn_and_unfinished_releases() {
        let releases = [
            json!({ "tag_name": "nightly", "name": "Nightly", "prerelease": true }),
            json!({ "tag_name": "v0.6.4", "name": "0.6.4 (DO NOT USE)", "prerelease": false }),
            json!({ "tag_name": "v0.6.3", "name": "0.6.3", "prerelease": false, "draft": false }),
        ];

        assert_eq!(working_version(&releases), Some("0.6.3".to_owned()));
        assert_eq!(working_version(&releases[..2]), None);
    }

    #[test]
    fn altstores_version_comes_from_its_own_source_and_not_its_beta() {
        let source = json!({ "apps": [
            { "bundleIdentifier": "com.rileytestut.AltStore.Beta", "versions": [{ "version": "2.3.5b" }] },
            { "bundleIdentifier": ALTSTORE, "versions": [{ "version": "2.3.4" }, { "version": "2.3.3" }] },
        ] });

        assert_eq!(altstore_version(&source), Some("2.3.4".to_owned()));
        assert_eq!(altstore_version(&json!({})), None);
    }

    #[test]
    fn a_suffixed_deb_is_not_the_plain_one() {
        assert!(is_plain_deb("astral-0.32.0.deb"));
        assert!(!is_plain_deb("astral-0.32.0-roothide.deb"));
        assert!(!is_plain_deb("astral-.deb"));
    }
}
