use astral_core::settings::pages::earlier_versions::{
    Beta, Next, Search, about, listed, report_line,
};

const LIST: &str = r#"
[[betas]]
version = "0.9.0"
date = "2026-12-28T10:00:00Z"
discord_build = "128739"

[[betas]]
version = "0.10.0"
date = "2026-12-29T10:00:00Z"
discord_build = "128739"

[[betas]]
version = "0.8.0"
date = "2026-12-27T10:00:00Z"
discord_build = "128186"

[[betas]]
version = "../0.7.0"
date = "2026-12-26T10:00:00Z"
discord_build = "128739"
"#;

fn betas(count: u32) -> Vec<Beta> {
    (0..count)
        .rev()
        .map(|minor| Beta {
            version: format!("0.{minor}.0"),
            date: "2026-12-30".into(),
            discord_build: "128739".into(),
        })
        .collect()
}

fn breaks_since(culprit: u32, count: u32) -> (Search, u32) {
    let betas = betas(count);

    let mut search = Search {
        broken: format!("0.{}.0", count - 1),
        working: None,
    };

    let mut tried = 0;

    while let Next::Try { version, tries } = search.next(&betas) {
        let minor: u32 = version
            .split('.')
            .nth(1)
            .and_then(|minor| minor.parse().ok())
            .expect("version");
        assert!(search.includes(&version));
        assert!(tries >= 1);
        search = search.answered(&version, minor < culprit);
        tried += 1;
        assert!(tried <= count, "the search never ends");
    }

    (search, tried)
}

#[test]
fn kept_betas_are_listed_newest_first() {
    let betas = listed(LIST);
    let versions: Vec<&str> = betas.iter().map(|beta| beta.version.as_str()).collect();

    assert_eq!(versions, ["0.10.0", "0.9.0", "0.8.0"]);
    assert_eq!(about(&betas[0], "128739"), "2026-12-29");
    assert!(about(&betas[2], "128739").starts_with("2026-12-27 · "));
    assert!(listed("not a list").is_empty());
}

#[test]
fn the_search_names_a_planted_version_in_a_few_steps() {
    for culprit in 1..30 {
        let (search, tried) = breaks_since(culprit, 30);

        assert_eq!(search.broken, format!("0.{culprit}.0"));
        assert_eq!(search.working, Some(format!("0.{}.0", culprit - 1)));
        assert!(tried <= 5, "{culprit} took {tried} steps");
    }
}

#[test]
fn a_problem_older_than_every_beta_ends_at_the_oldest() {
    let (search, _) = breaks_since(0, 12);

    assert_eq!(search.broken, "0.0.0");
    assert_eq!(search.working, None);
}

#[test]
fn a_bug_report_names_both_versions() {
    let search = Search {
        broken: "0.86.0".into(),
        working: Some("0.85.0".into()),
    };

    assert_eq!(
        report_line(&search, "128739"),
        "Broken since astral 0.86.0, works in astral 0.85.0. Discord build 128739."
    );
}
