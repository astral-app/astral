use astral_service::usage::{
    RANKS, Usage, credit, crossed, hours_of, next_rank, rank_of, read_check_in, summary,
};

const MINUTE: i64 = 60_000;
const DAY: i64 = 86_400_000;
const NOON: i64 = 20_000 * DAY + DAY / 2;

fn checked_in(minutes: u64, at: i64) -> Usage {
    Usage {
        minutes,
        day: at.div_euclid(DAY),
        day_minutes: 0,
        checked_in_at: at,
    }
}

#[test]
fn a_first_check_in_credits_at_most_fifteen_minutes() {
    let after = credit(Usage::default(), 40, NOON);
    assert_eq!(after.minutes, 15);
    assert_eq!(after.checked_in_at, NOON);
}

#[test]
fn a_check_in_never_credits_more_than_the_time_since_the_last_one() {
    let before = checked_in(100, NOON);
    assert_eq!(credit(before, 15, NOON + 4 * MINUTE).minutes, 104);
    assert_eq!(credit(before, 3, NOON + 30 * MINUTE).minutes, 103);
    assert_eq!(credit(before, 80, NOON + 90 * MINUTE).minutes, 180);
    assert_eq!(credit(before, 200, NOON + 90 * MINUTE).minutes, 190);
}

#[test]
fn rapid_check_ins_credit_nothing_and_keep_the_last_time() {
    let before = checked_in(100, NOON);
    let after = credit(before, 1, NOON + 59_000);
    assert_eq!(after, before);
}

#[test]
fn a_day_credits_at_most_twenty_four_hours() {
    let before = Usage {
        minutes: 5_000,
        day: NOON.div_euclid(DAY),
        day_minutes: 24 * 60 - 5,
        checked_in_at: NOON,
    };
    assert_eq!(credit(before, 15, NOON + 15 * MINUTE).minutes, 5_005);

    let full = Usage {
        day_minutes: 24 * 60,
        ..before
    };
    assert_eq!(credit(full, 15, NOON + 15 * MINUTE), full);

    let next_day = credit(full, 15, NOON + DAY);
    assert_eq!(next_day.minutes, 5_015);
    assert_eq!(next_day.day_minutes, 15);
}

#[test]
fn ranks_climb_from_iron_to_transcendent() {
    let names: Vec<&str> = RANKS.iter().map(|rank| rank.name).collect();
    assert_eq!(
        names,
        [
            "Iron Rank",
            "Bronze Rank",
            "Silver Rank",
            "Gold Rank",
            "Diamond Rank",
            "Transcendent Rank"
        ]
    );
    assert!(RANKS.windows(2).all(|pair| pair[0].hours < pair[1].hours));
    assert!(rank_of(99).is_none());
    assert_eq!(rank_of(100).map(|rank| rank.name), Some("Iron Rank"));
    assert_eq!(rank_of(2_999).map(|rank| rank.name), Some("Gold Rank"));
    assert_eq!(
        rank_of(6_000).map(|rank| rank.name),
        Some("Transcendent Rank")
    );
    assert_eq!(next_rank(750).map(|rank| rank.name), Some("Gold Rank"));
    assert!(next_rank(10_000).is_none());
}

#[test]
fn crossing_a_rank_is_noticed_once() {
    let below = checked_in(100 * 60 - 5, NOON);
    let after = credit(below, 15, NOON + 15 * MINUTE);
    assert_eq!(hours_of(after.minutes), 100);
    assert!(crossed(below, after));
    assert!(!crossed(after, credit(after, 15, NOON + 30 * MINUTE)));
}

#[test]
fn the_summary_names_the_rank_and_the_next_one() {
    let shown = summary(checked_in(320 * 60, NOON));
    assert_eq!(shown["hours"], 320);
    assert_eq!(shown["rank"]["name"], "Bronze Rank");
    assert_eq!(shown["next"]["name"], "Silver Rank");
    assert_eq!(shown["next"]["hours"], 750);
}

#[test]
fn check_ins_carry_whole_minutes() {
    assert_eq!(read_check_in(br#"{"minutes":15}"#), Some(15));
    assert_eq!(read_check_in(br#"{"minutes":-1}"#), None);
    assert_eq!(read_check_in(b"nope"), None);
}
