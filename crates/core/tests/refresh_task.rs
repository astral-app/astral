use astral_core::support::refresh_task::{
    CONTINUED_IDENTIFIER, IDENTIFIER, RefreshTask, continued, find, renamed, wake_session,
};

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
fn a_renamed_app_is_woken_by_a_download_instead() {
    let team = "com.hammerandchisel.discord.TEAM";
    let unreachable = find(&permitted(&[IDENTIFIER]), team, false);

    assert_eq!(
        wake_session(&unreachable, team, false).as_deref(),
        Some("com.hammerandchisel.discord.TEAM.astral-wake")
    );
    assert_eq!(wake_session(&unreachable, team, true), None);
    assert_eq!(wake_session(&unreachable, "", false), None);
    assert_eq!(wake_session(&RefreshTask::Undeclared, team, false), None);
    assert_eq!(
        wake_session(
            &find(&permitted(&[IDENTIFIER]), DISCORD, false),
            DISCORD,
            false
        ),
        None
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

#[test]
fn continued_work_gets_its_own_name_under_the_app() {
    let team = "com.hammerandchisel.discord.TEAM";
    let declared = permitted(&[IDENTIFIER, CONTINUED_IDENTIFIER]);
    let renamed_by_signer =
        permitted(&[&renamed(CONTINUED_IDENTIFIER, DISCORD, team).expect("renamed")]);

    assert_eq!(
        continued(&declared, DISCORD, false, 7).as_deref(),
        Some("com.hammerandchisel.discord.astral-work.7")
    );
    assert_eq!(
        continued(&renamed_by_signer, team, false, 8).as_deref(),
        Some("com.hammerandchisel.discord.TEAM.astral-work.8")
    );
    assert_eq!(continued(&declared, team, false, 7), None);
    assert_eq!(continued(&declared, DISCORD, true, 7), None);
    assert_eq!(
        continued(&permitted(&[IDENTIFIER]), DISCORD, false, 7),
        None
    );
}
