use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use astral_devices::dev::changed_between;
use astral_devices::saved_files::SavedFiles;

const WITHOUT_EVENTS: Duration = Duration::from_millis(500);

#[test]
fn a_replaced_file_is_noticed_every_time_and_a_build_folder_never() {
    let folder = std::env::temp_dir().join(format!("astral-saved-files-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("target")).expect("a folder");
    let file = folder.join("main.lua");
    std::fs::write(&file, "0").expect("saved");
    let saved = SavedFiles::in_folders(std::slice::from_ref(&folder), &["target"], WITHOUT_EVENTS);
    std::thread::sleep(Duration::from_millis(300));
    saved.settle();
    let mut slowest = Duration::ZERO;
    let mut total = Duration::ZERO;

    for number in 1..=20 {
        let copy = folder.join("main.lua.tmp");
        std::fs::write(&copy, number.to_string()).expect("saved");
        let started = Instant::now();
        std::fs::rename(&copy, &file).expect("replaced");
        saved.wait();
        saved.settle();
        total += started.elapsed();
        slowest = slowest.max(started.elapsed());
    }

    eprintln!("mean {:?}, slowest {slowest:?}", total / 20);
    assert!(slowest < Duration::from_secs(2));

    std::fs::write(folder.join("target/out"), "built").expect("saved");
    let started = Instant::now();
    saved.wait();
    assert!(started.elapsed() >= Duration::from_secs(1));
    std::fs::remove_dir_all(&folder).expect("removed");
}

#[test]
fn a_gone_file_and_an_older_copy_count_as_changes() {
    let at = |seconds| SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
    let before = BTreeMap::from([(PathBuf::from("a"), at(5)), (PathBuf::from("b"), at(5))]);
    let now = BTreeMap::from([(PathBuf::from("a"), at(3))]);

    assert_eq!(
        changed_between(&before, &now),
        [PathBuf::from("a"), PathBuf::from("b")]
    );
    assert!(changed_between(&before, &before).is_empty());
}
