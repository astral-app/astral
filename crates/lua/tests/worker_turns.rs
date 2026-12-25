use astral_lua::host::regex::Recent;
use astral_lua::host::worker::Turns;

#[test]
fn addons_take_turns_and_none_holds_every_thread() {
    let mut turns = Turns::new();

    for job in ["slow 1", "slow 2", "slow 3"] {
        turns.push("slow", job);
    }

    assert_eq!(turns.next(2), Some("slow 1"));
    assert_eq!(turns.next(2), Some("slow 2"));
    assert_eq!(turns.next(2), None);
    turns.push("quick", "quick 1");
    assert_eq!(turns.next(2), Some("quick 1"));
    turns.done("slow");
    turns.push("quick", "quick 2");
    assert_eq!(turns.next(2), Some("slow 3"));
    assert_eq!(turns.next(2), Some("quick 2"));
}

#[test]
fn a_full_cache_drops_only_what_was_unused_longest() {
    let mut recent = Recent::holding(2);
    recent.insert("a", 1);
    recent.insert("b", 2);
    assert_eq!(recent.get("a"), Some(1));
    recent.insert("c", 3);
    assert_eq!(recent.get("b"), None);
    assert_eq!((recent.get("a"), recent.get("c")), (Some(1), Some(3)));
}
