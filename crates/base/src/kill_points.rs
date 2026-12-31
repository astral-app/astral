use std::cell::RefCell;
use std::fs::{self, File};
use std::io::{Error, ErrorKind, Result};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::{Path, PathBuf};

/// How the simulated phone treats files.
#[derive(Clone, Copy, Debug, Default)]
pub struct Disk {
    pub refuses_hard_links: bool,
    pub removes_last_file_first: bool,
    pub loses_unflushed: bool,
}

pub enum Run<T> {
    Finished { value: T, steps: usize },
    Killed,
}

struct Plan {
    disk: Disk,
    left: usize,
    done: usize,
    unflushed: Vec<PathBuf>,
}

struct Killed;

thread_local! {
    static PLAN: RefCell<Option<Plan>> = const { RefCell::new(None) };
}

fn with_plan(change: impl FnOnce(&mut Plan)) {
    PLAN.with_borrow_mut(|plan| {
        if let Some(plan) = plan {
            change(plan);
        }
    });
}

/// Runs work until it has changed the disk `steps` times, then stops it for good, as if the phone had killed it.
pub fn run<T>(disk: Disk, steps: usize, work: impl FnOnce() -> T) -> Run<T> {
    PLAN.set(Some(Plan {
        disk,
        left: steps,
        done: 0,
        unflushed: Vec::new(),
    }));

    let outcome = catch_unwind(AssertUnwindSafe(work));
    let plan = PLAN.take();

    match outcome {
        Ok(value) => Run::Finished {
            value,
            steps: plan.map_or(0, |plan| plan.done),
        },
        Err(payload) if payload.is::<Killed>() => {
            for lost in plan
                .filter(|plan| plan.disk.loses_unflushed)
                .into_iter()
                .flat_map(|plan| plan.unflushed)
                .filter(|path| path.exists())
            {
                File::create(&lost).expect("empty a file that was not flushed");
            }

            Run::Killed
        }
        Err(payload) => resume_unwind(payload),
    }
}

pub(crate) fn armed() -> bool {
    PLAN.with_borrow(Option::is_some)
}

pub(crate) fn step() {
    let mut killed = false;

    with_plan(|plan| {
        killed = plan.left == 0;

        if !killed {
            plan.left -= 1;
            plan.done += 1;
        }
    });

    if killed {
        resume_unwind(Box::new(Killed));
    }
}

pub(crate) fn written(path: &Path) {
    with_plan(|plan| plan.unflushed.push(path.to_path_buf()));
}

pub(crate) fn flushed(path: &Path) {
    with_plan(|plan| plan.unflushed.retain(|unflushed| unflushed != path));
}

pub(crate) fn moved(from: &Path, to: &Path) {
    with_plan(|plan| {
        for unflushed in &mut plan.unflushed {
            if let Ok(inside) = unflushed.strip_prefix(from) {
                *unflushed = if inside.as_os_str().is_empty() {
                    to.to_path_buf()
                } else {
                    to.join(inside)
                };
            }
        }
    });
}

pub(crate) fn allow_hard_link() -> Result<()> {
    let refused = PLAN.with_borrow(|plan| {
        plan.as_ref()
            .is_some_and(|plan| plan.disk.refuses_hard_links)
    });

    if refused {
        Err(Error::from(ErrorKind::PermissionDenied))
    } else {
        Ok(())
    }
}

pub(crate) fn remove_dir_all(path: &Path) -> Result<()> {
    let mut entries: Vec<PathBuf> = fs::read_dir(path)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_>>()?;
    entries.sort();
    let last_first = PLAN.with_borrow(|plan| {
        plan.as_ref()
            .is_some_and(|plan| plan.disk.removes_last_file_first)
    });

    if last_first {
        entries.reverse();
    }

    for entry in entries {
        if entry.is_dir() {
            remove_dir_all(&entry)?;
        } else {
            step();
            fs::remove_file(entry)?;
        }
    }

    step();
    fs::remove_dir(path)
}
