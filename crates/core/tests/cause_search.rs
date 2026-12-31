use std::collections::BTreeSet;

use astral_core::plugins::cause_search::{
    End, Search, Stage, Step, Suspect, forget, most_launches, read, save,
};

const ADDONS: usize = 64;
const MOST_LAUNCHES: u32 = 8;
const TRIALS: u32 = 1000;
const TENTH: u32 = TRIALS / 10;

fn name(index: usize) -> String {
    format!("addon-{index:02}")
}

fn alone(count: usize) -> Vec<Suspect> {
    (0..count)
        .map(|index| Suspect {
            id: name(index),
            needs: Vec::new(),
        })
        .collect()
}

struct Found {
    end: End,
    tests: u32,
}

fn search(suspects: Vec<Suspect>, mut crashes: impl FnMut(&BTreeSet<String>) -> bool) -> Found {
    let mut search = Search::new(suspects);
    let mut tests = 0;

    loop {
        if matches!(
            search.stage(),
            Stage::Together | Stage::Halving | Stage::Confirming
        ) {
            tests += 1;
        }

        let crashed = crashes(&search.running());

        if !crashed {
            search.note_healthy();
        }

        match search.opened(crashed) {
            Step::Next(next) => search = next,
            Step::Ended(end) => return Found { end, tests },
        }
    }
}

struct Dice(u64);

impl Dice {
    fn below(&mut self, percent: u64) -> bool {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);

        (mixed ^ (mixed >> 31)) % 100 < percent
    }
}

#[test]
fn names_every_planted_addon_among_64_in_8_launches() {
    assert_eq!(most_launches(ADDONS), MOST_LAUNCHES);

    for planted in 0..ADDONS {
        let found = search(alone(ADDONS), |running| running.contains(&name(planted)));
        assert_eq!(found.end, End::Named(name(planted)));
        assert!(found.tests <= MOST_LAUNCHES, "{} launches", found.tests);
    }
}

#[test]
fn names_a_planted_addon_among_any_number() {
    for count in 1..40 {
        for planted in 0..count {
            let found = search(alone(count), |running| running.contains(&name(planted)));
            assert_eq!(found.end, End::Named(name(planted)));
            assert!(found.tests <= most_launches(count));
        }
    }
}

#[test]
fn a_pair_that_only_crashes_together_is_no_single_addon() {
    for (first, second) in [(0, 1), (0, 63), (31, 32), (5, 40), (62, 63)] {
        let found = search(alone(ADDONS), |running| {
            running.contains(&name(first)) && running.contains(&name(second))
        });
        assert_eq!(found.end, End::NoSingleAddon);
        assert!(found.tests <= MOST_LAUNCHES);
    }
}

#[test]
fn two_addons_that_each_crash_are_no_single_addon() {
    let found = search(alone(ADDONS), |running| {
        running.contains(&name(3)) || running.contains(&name(50))
    });
    assert_eq!(found.end, End::NoSingleAddon);
}

#[test]
fn addons_run_with_what_they_need() {
    let mut suspects = alone(20);

    for suspect in suspects.iter_mut().take(19) {
        suspect.needs = vec![name(19), "library".into()];
    }

    for planted in 0..20 {
        let found = search(suspects.clone(), |running| {
            for index in 0..19 {
                assert!(
                    !running.contains(&name(index))
                        || planted == 19 && !running.contains(&name(19))
                        || running.contains(&name(19)) && running.contains("library")
                );
            }

            running.contains(&name(planted))
        });
        assert_eq!(found.end, End::Named(name(planted)));
    }
}

#[test]
fn addons_that_need_each_other_do_not_stall_the_search() {
    let mut suspects = alone(4);
    suspects[0].needs = vec![name(1)];
    suspects[1].needs = vec![name(0)];
    let found = search(suspects, |running| running.contains(&name(3)));
    assert_eq!(found.end, End::Named(name(3)));
}

#[test]
fn a_crash_without_addons_ends_the_search() {
    assert_eq!(search(alone(8), |_| true).end, End::AlsoWithoutAddons);
}

#[test]
fn a_crash_after_the_healthy_mark_names_nothing() {
    assert_eq!(search(alone(8), |_| false).end, End::NotTogether);
}

#[test]
fn an_addon_that_crashes_at_random_never_gets_another_one_named() {
    let mut dice = Dice(1);

    for percent in (10..100).step_by(10) {
        for trial in 0..TRIALS as usize {
            let planted = trial % ADDONS;
            let found = search(alone(ADDONS), |running| {
                running.contains(&name(planted)) && dice.below(percent)
            });
            assert!(!matches!(found.end, End::Named(named) if named != name(planted)));
        }
    }
}

#[test]
fn crashes_that_no_addon_causes_name_one_in_less_than_a_tenth_of_searches() {
    let mut dice = Dice(2);

    for percent in (10..100).step_by(10) {
        let named = (0..TRIALS)
            .filter(|_| {
                matches!(
                    search(alone(ADDONS), |_| dice.below(percent)).end,
                    End::Named(_)
                )
            })
            .count() as u32;
        println!("{percent}% of launches crash: {named} of {TRIALS} searches name an addon");
        assert!(named < TENTH, "{percent}%: {named}");
    }
}

#[test]
fn a_launch_that_was_closed_early_is_repeated() {
    let Step::Next(first) = Search::new(alone(4)).opened(false) else {
        panic!("the search ended");
    };

    let mut healthy = first.clone();
    healthy.note_healthy();

    let Step::Next(together) = healthy.opened(false) else {
        panic!("the search ended");
    };

    assert_eq!(first.stage(), Stage::WithoutAddons);
    assert_eq!(together.stage(), Stage::Together);

    let Step::Next(repeated) = together.clone().opened(false) else {
        panic!("the search ended");
    };

    assert_eq!(repeated.running(), together.running());
    assert_eq!(repeated.launches(), together.launches() + 1);
}

#[test]
fn a_search_that_never_gets_an_answer_ends() {
    let mut search = Search::new(alone(4));

    for _ in 0..100 {
        match search.opened(false) {
            Step::Next(next) => search = next,
            Step::Ended(end) => {
                assert_eq!(end, End::NoSingleAddon);
                return;
            }
        }
    }

    panic!("the search went on");
}

#[test]
fn a_search_survives_a_restart_and_a_damaged_one_is_dropped() {
    let root = std::env::temp_dir().join(format!("astral-cause-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    assert!(read(&root).is_none());

    let mut suspects = alone(3);
    suspects[1].needs = vec![name(0)];
    let search = Search::new(suspects);
    assert!(save(&root, &search));
    assert_eq!(read(&root), Some(search));

    let file = root.join("cause-search.toml");
    let whole = std::fs::read_to_string(&file).unwrap();

    for damaged in [
        String::new(),
        whole[..whole.len() / 2].to_owned(),
        whole.replace("to = 3", "to = 9"),
        whole.replace("from = 0", "from = 3"),
    ] {
        std::fs::write(&file, damaged).unwrap();
        assert!(read(&root).is_none());
    }

    forget(&root);
    assert!(!file.exists());
    std::fs::remove_dir_all(root).unwrap();
}
