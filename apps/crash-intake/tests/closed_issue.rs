use astral_crash_intake::closed_issue::{addon_version, told};
use serde_json::{Value, json};

const BODY: &str = "<!-- astral-crash:0123456789abcdef -->\n**plugin** · reported 1 time(s)\n\n- Plugin: `astral.valid-user`\n\n```\nx\n```";

fn comment(body: &str, role: &str, kind: &str) -> Value {
    json!({ "body": body, "authorAssociation": role, "author": { "__typename": kind } })
}

fn issue(comments: &[Value]) -> Value {
    json!({
        "body": BODY,
        "closedByPullRequestsReferences": { "nodes": [{ "number": 5, "merged": true }] },
        "timelineItems": { "nodes": [{ "closer": { "number": 6, "merged": false } }] },
        "comments": { "nodes": comments },
    })
}

#[test]
fn a_maintainers_word_beats_the_pull_request_that_closed_the_issue() {
    let named = issue(&[
        comment("Fixed in #9", "MEMBER", "User"),
        comment(
            "fixed in https://github.com/astral-app/astral/pull/12, thanks",
            "OWNER",
            "User",
        ),
        comment("Fixed in #99", "NONE", "User"),
    ]);

    assert_eq!(told(&named)[0].pull, Some(12));
    assert_eq!(told(&issue(&[]))[0].pull, Some(5));
    assert_eq!(
        told(&issue(&[]))[0].plugin.as_deref(),
        Some("astral.valid-user")
    );
}

#[test]
fn an_issue_covers_the_crashes_astral_added_to_it_but_not_what_people_paste() {
    let other = "<!-- astral-crash:fedcba9876543210 -->\n**plugin**";
    let covered = |kind: &str| told(&issue(&[comment(other, "NONE", kind)])).len();

    assert_eq!(covered("Bot"), 2);
    assert_eq!(covered("User"), 1);
}

#[test]
fn the_version_of_an_addon_comes_from_its_manifest() {
    let files = json!([
        { "filename": "packages/addons/plugins/other/manifest.toml", "patch": "\n+version = \"9.0.0\"" },
        { "filename": "packages/addons/plugins/valid-user/manifest.toml", "patch": "@@\n-version = \"1.0.0\"\n+version = \"1.0.1\"" },
    ]);

    assert_eq!(
        addon_version(&files, "astral.valid-user").as_deref(),
        Some("1.0.1")
    );
    assert_eq!(addon_version(&files, "astral.none"), None);
}
