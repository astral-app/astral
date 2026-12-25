use astral_core::app::held_replies::{HeldReplies, HeldReply};

const NOW_MS: i64 = 1_800_000_000_000;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const LIMIT: usize = 32;

fn reply(plugin: &str, text: &str, at_ms: i64) -> HeldReply {
    HeldReply {
        plugin: plugin.to_owned(),
        channel: "1".to_owned(),
        message: "2".to_owned(),
        text: text.to_owned(),
        at_ms,
    }
}

#[test]
fn a_reply_waits_across_launches_until_its_addon_listens() {
    let state = std::env::temp_dir().join(format!("astral-held-replies-{}", std::process::id()));
    std::fs::create_dir_all(&state).unwrap();
    let waiting = reply("notifier", "on my \"way\"\nsoon", NOW_MS);
    let other = reply("other", "hello", NOW_MS);
    assert!(HeldReplies::in_directory(&state).hold(waiting.clone()));
    assert!(HeldReplies::in_directory(&state).hold(other.clone()));

    let restarted = HeldReplies::in_directory(&state);
    assert_eq!(restarted.take_for(&[], NOW_MS), []);
    assert_eq!(
        restarted.take_for(&["notifier".to_owned()], NOW_MS),
        [waiting]
    );
    assert_eq!(restarted.take_for(&["notifier".to_owned()], NOW_MS), []);
    assert_eq!(restarted.all(), [other]);

    assert_eq!(
        restarted.take_for(&["other".to_owned()], NOW_MS + DAY_MS),
        []
    );
    assert_eq!(restarted.all(), []);

    for index in 0..=LIMIT {
        restarted.hold(reply("notifier", &index.to_string(), NOW_MS));
    }

    let kept = restarted.all();
    assert_eq!(kept.len(), LIMIT);
    assert_eq!(kept[0].text, "1");
    let _ = std::fs::remove_dir_all(&state);
}
