use astral_service::runners::{Asking, Desk, STARTING_MS, Turn, WAITING_MS, Wish};

const NOW: u64 = 1_000_000;

fn asking(run: &str, main: bool, online: usize, busy: usize) -> Asking {
    Asking {
        run: run.to_owned(),
        main,
        wish: Wish {
            job: "Build the Rust tests".to_owned(),
            online,
            busy,
            takes_ms: 0,
            saves_ms: None,
            spare: false,
        },
    }
}

fn granted() -> Turn {
    Turn {
        granted: true,
        ahead: 0,
        too_long: false,
    }
}

fn behind(ahead: usize) -> Turn {
    Turn {
        granted: false,
        ahead,
        too_long: false,
    }
}

#[test]
fn an_idle_runner_goes_to_one_job_until_it_had_time_to_start() {
    let mut desk = Desk::default();

    assert_eq!(desk.ask(&asking("1-1", false, 1, 0), NOW), granted());
    assert_eq!(desk.ask(&asking("1-1", false, 1, 0), NOW + 1), granted());
    assert_eq!(desk.ask(&asking("2-1", true, 1, 0), NOW + 2), behind(0));
    assert_eq!(
        desk.ask(&asking("2-1", true, 1, 0), NOW + STARTING_MS / 2),
        behind(0)
    );
    assert_eq!(
        desk.ask(&asking("2-1", true, 1, 0), NOW + STARTING_MS),
        granted()
    );
}

#[test]
fn main_goes_first_and_then_whoever_waited_longest() {
    let mut desk = Desk::default();

    assert_eq!(desk.ask(&asking("1-1", false, 1, 1), NOW), behind(0));
    assert_eq!(desk.ask(&asking("2-1", false, 1, 1), NOW + 1), behind(1));
    assert_eq!(desk.ask(&asking("3-1", true, 1, 1), NOW + 2), behind(0));
    assert_eq!(desk.ask(&asking("1-1", false, 1, 0), NOW + 3), behind(1));
    assert_eq!(desk.ask(&asking("3-1", true, 1, 0), NOW + 4), granted());
}

#[test]
fn a_place_is_lost_when_nobody_asks_any_more() {
    let mut desk = Desk::default();

    assert_eq!(desk.ask(&asking("1-1", true, 1, 1), NOW), behind(0));
    assert_eq!(desk.ask(&asking("2-1", false, 1, 0), NOW + 1), behind(1));
    assert_eq!(
        desk.ask(&asking("2-1", false, 1, 0), NOW + WAITING_MS),
        granted()
    );
}

#[test]
fn several_runners_are_handed_out_at_once() {
    let mut desk = Desk::default();

    assert_eq!(desk.ask(&asking("1-1", false, 2, 0), NOW), granted());
    assert_eq!(desk.ask(&asking("2-1", false, 2, 0), NOW + 1), granted());
    assert_eq!(desk.ask(&asking("3-1", false, 2, 1), NOW + 2), behind(0));
}

#[test]
fn nothing_is_granted_without_a_runner() {
    assert_eq!(
        Desk::default().ask(&asking("1-1", true, 0, 0), NOW),
        behind(0)
    );
}

fn timed(run: &str, busy: usize, takes: u64, saves: u64) -> Asking {
    let mut asking = asking(run, false, 1, busy);
    asking.wish.takes_ms = takes;
    asking.wish.saves_ms = Some(saves);
    asking
}

#[test]
fn a_job_does_not_wait_longer_than_the_homelab_saves() {
    let mut desk = Desk::default();
    let minute = 60_000;

    assert!(desk.ask(&timed("1-1", 0, 5 * minute, 0), NOW).granted);

    let later = NOW + 2 * minute;
    assert!(
        desk.ask(&timed("2-1", 1, minute, 2 * minute), later)
            .too_long
    );
    assert!(
        !desk
            .ask(&timed("3-1", 1, minute, 4 * minute), later)
            .too_long
    );
    assert!(
        desk.ask(&timed("4-1", 1, minute, 7 * minute / 2), later + 1)
            .too_long,
        "the third job goes first and takes a minute"
    );
    assert!(
        desk.ask(&timed("3-1", 0, minute, 4 * minute), NOW + 5 * minute)
            .granted
    );
}

#[test]
fn nobody_gives_up_while_a_job_of_unknown_length_runs() {
    let mut desk = Desk::default();

    assert!(!desk.ask(&timed("1-1", 1, 1, 0), NOW).too_long);
}

#[test]
fn spare_time_work_sees_who_waits() {
    let mut desk = Desk::default();
    assert_eq!(desk.waiting(NOW), 0);

    desk.ask(&asking("1-1", false, 1, 1), NOW);
    desk.ask(&asking("2-1", false, 1, 1), NOW + 1);
    assert_eq!(desk.waiting(NOW + 2), 2);
    assert_eq!(desk.waiting(NOW + WAITING_MS), 1);

    desk.ask(&asking("2-1", false, 1, 0), NOW + WAITING_MS);
    assert_eq!(desk.waiting(NOW + WAITING_MS), 0);
}

#[test]
fn spare_time_work_lets_everybody_else_go_first() {
    let mut desk = Desk::default();
    let mut fuzzing = asking("1-1", true, 1, 1);
    fuzzing.wish.spare = true;

    assert_eq!(desk.ask(&fuzzing, NOW), behind(0));
    assert_eq!(desk.waiting(NOW), 0);

    desk.ask(&asking("2-1", false, 1, 1), NOW + 1);
    fuzzing.wish.busy = 0;
    assert_eq!(desk.ask(&fuzzing, NOW + 2), behind(1));
    assert_eq!(desk.ask(&asking("2-1", false, 1, 0), NOW + 3), granted());
}
