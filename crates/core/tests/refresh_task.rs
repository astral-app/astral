use astral_core::support::refresh_task::{IDENTIFIER, RefreshTask, find, renamed};

const DISCORD: &str = "com.hammerandchisel.discord";

fn permitted(identifiers: &[&str]) -> Vec<String> {
    identifiers.iter().map(|&text| text.to_owned()).collect()
}

#[test]
fn finds_the_task_under_the_app() {
    let declared = permitted(&["com.hammerandchisel.discord.sync", IDENTIFIER]);
    assert_eq!(
        find(&declared, DISCORD, false),
        RefreshTask::Ready(IDENTIFIER.to_owned())
    );
}

#[test]
fn follows_a_signer_that_renames_the_task() {
    let declared = permitted(&["com.hammerandchisel.discord.TEAM.astral-refresh"]);
    assert_eq!(
        find(&declared, "com.hammerandchisel.discord.TEAM", false),
        RefreshTask::Ready("com.hammerandchisel.discord.TEAM.astral-refresh".to_owned())
    );
}

#[test]
fn reports_a_task_ios_would_never_launch() {
    let declared = permitted(&[IDENTIFIER]);

    for bundle in [
        "com.hammerandchisel.discord.TEAM",
        "com.hammerandchisel.disc",
        "",
    ] {
        assert_eq!(
            find(&declared, bundle, false),
            RefreshTask::Unreachable,
            "{bundle}"
        );
    }

    assert_eq!(find(&declared, DISCORD, true), RefreshTask::Unreachable);
    assert_eq!(
        find(
            &permitted(&["com.hammerandchisel.discord.sync"]),
            DISCORD,
            false
        ),
        RefreshTask::Undeclared
    );
}

#[test]
fn renames_only_tasks_under_the_old_app() {
    assert_eq!(
        renamed(IDENTIFIER, DISCORD, "dev.example.discord").as_deref(),
        Some("dev.example.discord.astral-refresh")
    );
    assert_eq!(
        renamed("com.other.task", DISCORD, "dev.example.discord"),
        None
    );
}
