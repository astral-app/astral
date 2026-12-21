use serde_json::{Map, Value, json};

const RELEASES: &str = "https://api.github.com/repos/astral-app/astral/releases?per_page=1";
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

pub fn latest() -> Value {
    let token = astral_tools_build::flags::environment("GITHUB_TOKEN");
    let mut request = ureq::get(RELEASES).header("accept", "application/vnd.github+json");

    if !token.is_empty() {
        request = request.header("authorization", &format!("Bearer {token}"));
    }

    let newest = request
        .call()
        .ok()
        .and_then(|response| response.into_body().read_to_string().ok())
        .and_then(|body| serde_json::from_str::<Vec<Value>>(&body).ok())
        .and_then(|releases| releases.into_iter().next());

    newest.as_ref().map_or(Value::Null, snapshot)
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
    fn a_suffixed_deb_is_not_the_plain_one() {
        assert!(is_plain_deb("astral-0.32.0.deb"));
        assert!(!is_plain_deb("astral-0.32.0-roothide.deb"));
        assert!(!is_plain_deb("astral-.deb"));
    }
}
