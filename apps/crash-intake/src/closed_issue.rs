use serde_json::Value;

use crate::issue_text::{head, marked};

const PLUGIN: &str = "\n- Plugin: `";
const FIXED_IN: &str = "fixed in ";
const MAINTAINERS: [&str; 3] = ["OWNER", "MEMBER", "COLLABORATOR"];

/// What an issue says about one crash: the addon at fault, and the pull request that fixed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub fingerprint: String,
    pub plugin: Option<String>,
    pub pull: Option<u64>,
}

fn nodes<'a>(value: &'a Value, path: &str) -> impl DoubleEndedIterator<Item = &'a Value> {
    value
        .pointer(path)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn plugin(head: &str) -> Option<String> {
    let (id, _) = head.split_once(PLUGIN)?.1.split_once('`')?;
    let name = id.strip_prefix("astral.")?;
    let valid = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');

    valid.then(|| id.to_owned())
}

/// Reads "Fixed in #12" or the same with the pull request's address.
fn named_fix(comment: &str) -> Option<u64> {
    let lowered = comment.to_ascii_lowercase();
    let rest = lowered.strip_prefix(FIXED_IN)?;
    let number = match rest.strip_prefix('#') {
        Some(number) => number,
        None => {
            rest.strip_prefix("https://github.com/")?
                .split_whitespace()
                .next()?
                .split_once("/pull/")?
                .1
        }
    };
    let end = number
        .find(|letter: char| !letter.is_ascii_digit())
        .unwrap_or(number.len());

    number[..end].parse().ok()
}

fn by_bot(comment: &Value) -> bool {
    comment["author"]["__typename"] == "Bot"
}

fn by_maintainer(comment: &Value) -> bool {
    comment["author"]["__typename"] == "User"
        && comment["authorAssociation"]
            .as_str()
            .is_some_and(|role| MAINTAINERS.contains(&role))
}

fn merged(pull: &Value) -> Option<u64> {
    pull["merged"]
        .as_bool()
        .filter(|merged| *merged)
        .and_then(|_| pull["number"].as_u64())
}

/// Every crash an issue covers, with the same answer for each.
pub fn told(issue: &Value) -> Vec<Told> {
    let text = |value: &Value| value["body"].as_str().unwrap_or_default().to_owned();
    let body = text(issue);
    let plugin = plugin(head(&body));
    let comments: Vec<&Value> = nodes(issue, "/comments/nodes").collect();
    let pull = comments
        .iter()
        .rev()
        .filter(|comment| by_maintainer(comment))
        .find_map(|comment| named_fix(&text(comment)))
        .or_else(|| nodes(issue, "/timelineItems/nodes").find_map(|event| merged(&event["closer"])))
        .or_else(|| nodes(issue, "/closedByPullRequestsReferences/nodes").find_map(merged));
    let mut fingerprints: Vec<String> = std::iter::once(body)
        .chain(
            comments
                .iter()
                .filter(|comment| by_bot(comment))
                .map(|comment| text(comment)),
        )
        .filter_map(|body| marked(&body).map(str::to_owned))
        .collect();
    fingerprints.sort();
    fingerprints.dedup();

    fingerprints
        .into_iter()
        .map(|fingerprint| Told {
            fingerprint,
            plugin: plugin.clone(),
            pull,
        })
        .collect()
}

/// The version an addon got in a pull request, from the change to its manifest.
pub fn addon_version(files: &Value, addon: &str) -> Option<String> {
    let name = addon.strip_prefix("astral.")?;
    let manifest = format!("packages/addons/plugins/{name}/manifest.toml");

    files
        .as_array()?
        .iter()
        .find(|file| file["filename"] == manifest.as_str())?["patch"]
        .as_str()?
        .lines()
        .find_map(|line| line.strip_prefix("+version = \"")?.strip_suffix('"'))
        .map(str::to_owned)
}
