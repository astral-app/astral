use astral_lint::repo_sync::{SyncState, SyncStep, blob_id, plan};

fn state(base: Option<&str>, local: &str, remote: Option<&str>) -> SyncState {
    SyncState {
        base: base.map(blob_id),
        local: local.to_owned(),
        remote: remote.map(blob_id),
    }
}

#[test]
fn blob_ids_match_git() {
    assert_eq!(blob_id(""), "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391");
    assert_eq!(
        blob_id("hello\n"),
        "ce013625030ba8dba906f756967f9e9ca394464a"
    );
}

#[test]
fn sync_takes_the_side_that_moved() {
    assert_eq!(plan(&state(None, "a", None)), SyncStep::Push);
    assert_eq!(plan(&state(Some("a"), "b", Some("b"))), SyncStep::Same);
    assert_eq!(plan(&state(Some("a"), "b", Some("a"))), SyncStep::Push);
    assert_eq!(plan(&state(Some("a"), "a", Some("c"))), SyncStep::Pull);
    assert_eq!(plan(&state(Some("a"), "b", Some("c"))), SyncStep::Conflict);
    assert_eq!(plan(&state(None, "b", Some("c"))), SyncStep::Conflict);
}
