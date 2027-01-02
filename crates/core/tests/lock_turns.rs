use std::sync::mpsc;
use std::time::Duration;

use astral_core::lua::host as lua_host;

use crate::support::{developer_settings, eval, start_host, stop_host, work, write};

const HOLDS: usize = 100;
const ADDONS: usize = 80;
const LONGER_THAN_PATIENCE: Duration = Duration::from_millis(5);
const PATIENCE: Duration = Duration::from_secs(90);
const FEWEST_TURNS: usize = 5;

fn lock_waits() -> u64 {
    lua_host::lock_wait_stats()["lockWaits"]
        .as_u64()
        .unwrap_or_default()
}

fn draw_through_other_holds(rows: usize) -> usize {
    let (taken, holds) = mpsc::channel();
    let (answered, answers) = mpsc::channel();

    let holder = std::thread::spawn(move || {
        for _ in 0..rows {
            let held = lua_host::lock();
            taken.send(()).expect("the drawing thread");
            answers.recv().expect("an answer");
            drop(held);
        }
    });

    let refused = (0..rows)
        .filter(|_| {
            holds.recv().expect("a hold");
            let is_refused = lua_host::try_lock().is_none();
            answered.send(()).expect("the holder");
            is_refused
        })
        .count();
    holder.join().expect("the holder");

    refused
}

#[test]
fn one_screen_update_waits_for_addons_only_once() {
    let before = lock_waits();
    let refused = lua_host::while_drawing(|| draw_through_other_holds(HOLDS));

    assert_eq!(refused, HOLDS);
    assert_eq!(lock_waits() - before, 1);

    let next = lock_waits();
    lua_host::while_drawing(|| draw_through_other_holds(HOLDS));
    assert_eq!(lock_waits() - next, 1);

    let outside = lock_waits();
    std::thread::sleep(LONGER_THAN_PATIENCE);
    draw_through_other_holds(3);
    assert_eq!(lock_waits() - outside, 3);
}

fn identifier(index: usize) -> String {
    format!("astral.litter-{index}")
}

fn memory_of(index: usize) -> usize {
    lua_host::find(&identifier(index))
        .and_then(|plugin| unsafe { (*plugin).lua() })
        .map_or(0, |lua| lua.memory())
}

fn memories() -> Vec<usize> {
    let _held = lua_host::lock();

    (0..ADDONS).map(memory_of).collect()
}

fn collected_since(before: &[usize]) -> Vec<usize> {
    memories()
        .into_iter()
        .zip(before)
        .enumerate()
        .filter(|(_, (now, before))| *now != **before)
        .map(|(index, _)| index)
        .collect()
}

#[test]
fn a_memory_warning_lets_others_in_after_each_addon() {
    let root = work("memory-warning");

    for index in 0..ADDONS {
        let folder = root.join("plugins").join(format!("litter-{index}"));
        write(
            &folder.join("manifest.toml"),
            &format!(
                "id = '{0}'\nname = '{0}'\nversion = '1.0'\nmain = 'main.lua'\npermissions = []\n",
                identifier(index)
            ),
        );
        write(&folder.join("main.lua"), "");
    }

    start_host(&root, developer_settings(&root), None);
    let heaviest = ADDONS / 2;

    for index in 0..ADDONS {
        let kept = if index == heaviest { 1_000_000 } else { 1 };
        let made = eval(
            &identifier(index),
            &format!(
                "astral.state.kept = string.rep('x', {kept}) for index = 1, 200 do local litter = {{ index, {{ index }} }} litter[2][1] = litter end"
            ),
        );
        assert_eq!(made, "");
    }

    let before = memories();
    lua_host::emit_event("app.memory_warning");
    let mut turns: Vec<Vec<usize>> = Vec::new();
    let begun = std::time::Instant::now();

    while turns.last().is_none_or(|seen| seen.len() < ADDONS) && begun.elapsed() < PATIENCE {
        let seen = collected_since(&before);

        if turns.last() != Some(&seen) {
            turns.push(seen);
        }
    }

    let first = turns.iter().find(|seen| !seen.is_empty());
    assert!(
        first.is_some_and(|seen| seen.contains(&heaviest)),
        "{turns:?} {before:?} {:?}",
        memories()
    );
    assert_eq!(turns.last().map(Vec::len), Some(ADDONS));
    assert!(turns.len() > FEWEST_TURNS, "{} turns", turns.len());
    stop_host();
}

#[cfg(target_vendor = "apple")]
mod boosts {
    use std::sync::mpsc;

    use astral_core::lua::host as lua_host;
    use astral_core::support::thread_priority::{Priority, lower_current};

    fn boosts() -> u64 {
        lua_host::lock_wait_stats()["boosts"]
            .as_u64()
            .unwrap_or_default()
    }

    fn boosts_while_waiting_for(lowers_itself: bool) -> u64 {
        let (taken, held) = mpsc::channel();
        let (finish, finished) = mpsc::channel();

        let holder = std::thread::spawn(move || {
            if lowers_itself {
                lower_current(Priority::Utility);
            }

            let _held = lua_host::lock();
            taken.send(()).expect("the drawing thread");
            finished.recv().expect("the end");
        });

        held.recv().expect("the hold");
        let before = boosts();
        assert!(lua_host::try_lock().is_none());
        let begun = boosts() - before;
        finish.send(()).expect("the holder");
        holder.join().expect("the holder");
        drop(lua_host::lock());

        begun
    }

    #[test]
    fn a_waiting_screen_hurries_only_addon_jobs_at_a_lowered_priority() {
        assert_eq!(boosts_while_waiting_for(true), 1);
        assert_eq!(boosts_while_waiting_for(false), 0);
        assert_eq!(boosts_while_waiting_for(true), 1);
    }
}
