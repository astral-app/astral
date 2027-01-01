//! Turns reported crashes into GitHub issues, and learns from closed ones which version fixes a crash.

use astral_github_app::{GitHub, REPOSITORY};
use serde_json::{Value, json};
use worker::Result;

use crate::closed_issue::{Told, addon_version, told};
use crate::crash::{Crash, Issue};
use crate::fixes::{Fix, release};
use crate::issue_text::{body, outdated, title};

const RELEASES: usize = 100;
const QUERY: &str = "query($search: String!) { search(query: $search, type: ISSUE, first: 100) { nodes { ... on Issue { \
     number body \
     closedByPullRequestsReferences(first: 5) { nodes { number merged } } \
     timelineItems(itemTypes: CLOSED_EVENT, last: 1) { nodes { ... on ClosedEvent { closer { ... on PullRequest { number merged } } } } } \
     comments(last: 30) { nodes { body authorAssociation author { __typename } } } } } } }";

fn path(rest: &str) -> String {
    format!("/repos/{REPOSITORY}/{rest}")
}

fn platform_label(crash: &Crash) -> &'static str {
    match crash.report["environment"]["platform"].as_str() {
        Some("ios") => "iOS",
        _ => "Android",
    }
}

async fn comment(github: &GitHub, number: u64, text: &str) -> Result<()> {
    github
        .post(
            &path(&format!("issues/{number}/comments")),
            &json!({ "body": text }),
        )
        .await?;

    Ok(())
}

/// Released versions of astral with the day they came out, newest first.
pub async fn releases(github: &GitHub) -> Result<Vec<(String, String)>> {
    let listed = github
        .get(&path(&format!("releases?per_page={RELEASES}")))
        .await?;
    let mut found: Vec<(String, String)> = listed
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let version = entry["tag_name"].as_str()?.strip_prefix('v')?;
            let published = entry["published_at"].as_str()?;

            release(version).map(|_| (version.to_owned(), published.to_owned()))
        })
        .collect();
    found.sort_by(|a, b| b.1.cmp(&a.1));

    Ok(found)
}

/// Opens an issue for a crash nobody reported before.
pub async fn open(github: &GitHub, fingerprint: &str, crash: &Crash) -> Result<Issue> {
    let opened = github
        .post(
            &path("issues"),
            &json!({
                "title": title(crash),
                "body": body(fingerprint, crash),
                "labels": ["crash", platform_label(crash)],
            }),
        )
        .await?;

    Ok(Issue {
        number: opened["number"].as_u64().unwrap_or_default(),
        url: opened["html_url"].as_str().unwrap_or_default().to_owned(),
    })
}

/// Closes a new issue that only builds older than the newest release have.
pub async fn close_outdated(
    github: &GitHub,
    number: u64,
    crash: &Crash,
    current: &str,
) -> Result<()> {
    let Some(newest) = outdated(&crash.versions, current) else {
        return Ok(());
    };

    comment(
        github,
        number,
        &format!("Only astral {newest} reported this, older than the newest release {current}."),
    )
    .await?;
    github
        .post(
            &path(&format!("issues/{number}/labels")),
            &json!({ "labels": ["outdated client"] }),
        )
        .await?;
    github
        .patch(
            &path(&format!("issues/{number}")),
            &json!({ "state": "closed", "state_reason": "not_planned" }),
        )
        .await?;

    Ok(())
}

/// Tells an issue what is new, and opens it again when a version with the fix still crashes.
pub async fn tell(github: &GitHub, number: u64, fingerprint: &str, crash: &Crash) -> Result<Issue> {
    comment(github, number, &body(fingerprint, crash)).await?;
    let issue = path(&format!("issues/{number}"));

    if crash.returned && github.get(&issue).await?["state"] == "closed" {
        github.patch(&issue, &json!({ "state": "open" })).await?;
        comment(
            github,
            number,
            "A version that has the recorded fix still reports this.",
        )
        .await?;
    }

    Ok(Issue {
        number,
        url: format!("https://github.com/{REPOSITORY}/issues/{number}"),
    })
}

/// Crash issues changed since a moment, oldest first, a page at a time.
pub async fn changed_issues(github: &GitHub, since: &str, page: usize) -> Result<Vec<Value>> {
    let listed = github
        .get(&path(&format!(
            "issues?labels=crash&state=all&sort=updated&direction=asc&per_page=100&page={page}&since={since}"
        )))
        .await?;

    Ok(listed.as_array().cloned().unwrap_or_default())
}

/// What the crash issues of a search say about the crashes they cover.
pub async fn search(github: &GitHub, query: &str) -> Result<Vec<Told>> {
    let found = github
        .post(
            "/graphql",
            &json!({
                "query": QUERY,
                "variables": { "search": format!("repo:{REPOSITORY} is:issue label:crash {query}") },
            }),
        )
        .await?;
    let Some(nodes) = found
        .pointer("/data/search/nodes")
        .and_then(Value::as_array)
    else {
        return Err(format!("GitHub didn't search the crash issues: {found}").into());
    };

    Ok(nodes.iter().flat_map(told).collect())
}

async fn contains(github: &GitHub, version: &str, commit: &str) -> Result<bool> {
    let compared = github
        .get(&path(&format!("compare/{commit}...v{version}?per_page=1")))
        .await?;

    Ok(matches!(
        compared["status"].as_str(),
        Some("ahead" | "identical")
    ))
}

/// The first version that has a merged pull request: of the addon it changed, or else of astral.
pub async fn fix_from(
    github: &GitHub,
    pull: u64,
    plugin: Option<&str>,
    releases: &[(String, String)],
) -> Result<Option<Fix>> {
    let merged = github.get(&path(&format!("pulls/{pull}"))).await?;
    let (Some(commit), Some(at)) = (
        merged["merge_commit_sha"].as_str(),
        merged["merged_at"].as_str(),
    ) else {
        return Ok(None);
    };

    if let Some(addon) = plugin {
        let files = github
            .get(&path(&format!("pulls/{pull}/files?per_page=100")))
            .await?;

        if let Some(version) = addon_version(&files, addon) {
            return Ok(Some(Fix {
                addon: Some(addon.to_owned()),
                version,
            }));
        }
    }

    for (version, published) in releases.iter().rev() {
        if published.as_str() > at && contains(github, version, commit).await? {
            return Ok(Some(Fix {
                addon: None,
                version: version.clone(),
            }));
        }
    }

    Ok(None)
}
