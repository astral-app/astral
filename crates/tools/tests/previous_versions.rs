use astral_core::plugins::package::ApiVersion;
use astral_tools::previous_versions::{Candidate, choose, signature_commits};

fn candidate(version: &str, floor: ApiVersion) -> Candidate {
    Candidate {
        version: version.into(),
        floor,
        commit: format!("commit-{version}"),
        folder: "packages/addons/plugins/example".into(),
        permissions: Vec::new(),
    }
}

#[test]
fn keeps_the_newest_version_for_each_lower_floor() {
    let newest_first = [
        candidate("0.0.12", ApiVersion::new(0, 2, 0)),
        candidate("0.0.11", ApiVersion::new(0, 1, 43)),
        candidate("0.0.10", ApiVersion::new(0, 1, 43)),
        candidate("0.0.9", ApiVersion::new(0, 1, 8)),
        candidate("0.0.8", ApiVersion::new(0, 1, 5)),
        candidate("0.0.7", ApiVersion::new(0, 1, 0)),
    ];
    let kept: Vec<String> = choose(&newest_first, ApiVersion::new(0, 2, 0), 3)
        .into_iter()
        .map(|found| found.version)
        .collect();

    assert_eq!(kept, ["0.0.11", "0.0.9", "0.0.8"]);
}

#[test]
fn keeps_nothing_when_every_version_needs_the_current_api() {
    let newest_first = [candidate("0.0.2", ApiVersion::new(0, 2, 0))];
    assert!(choose(&newest_first, ApiVersion::new(0, 2, 0), 3).is_empty());
}

#[test]
fn reads_each_commit_with_the_path_it_had() {
    let log = "commit aaa\n\npackages/addons/plugins/x/signature\ncommit bbb\n\npackages/plugins/x/signature\n";
    assert_eq!(
        signature_commits(log),
        [
            (
                "aaa".to_owned(),
                "packages/addons/plugins/x/signature".to_owned()
            ),
            ("bbb".to_owned(), "packages/plugins/x/signature".to_owned()),
        ]
    );
}
