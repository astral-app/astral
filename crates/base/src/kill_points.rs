use std::cell::RefCell;
use std::fs::{self, File};
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

const KILLED: libc::c_int = 77;

/// How the simulated phone treats files.
#[derive(Clone, Copy, Debug, Default)]
pub struct Disk {
    pub refuses_hard_links: bool,
    pub removes_last_file_first: bool,
    pub loses_unflushed: bool,
}

struct Plan {
    disk: Disk,
    left: Option<usize>,
    done: usize,
    unflushed: Vec<PathBuf>,
}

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

fn begin(disk: Disk, left: Option<usize>) {
    PLAN.set(Some(Plan {
        disk,
        left,
        done: 0,
        unflushed: Vec::new(),
    }));
}

/// How many times work changes the disk.
pub fn steps(disk: Disk, work: impl FnOnce()) -> usize {
    begin(disk, None);
    work();

    PLAN.take().map_or(0, |plan| plan.done)
}

/// Runs work in a process of its own that ends before change number `steps`. False when the work was done by then.
pub fn killed_after(disk: Disk, steps: usize, work: impl FnOnce()) -> bool {
    let child = unsafe { libc::fork() };
    assert!(child >= 0, "fork: {}", Error::last_os_error());

    if child == 0 {
        begin(disk, Some(steps));
        work();
        unsafe { libc::_exit(0) };
    }

    let mut status = 0;
    assert_eq!(unsafe { libc::waitpid(child, &raw mut status, 0) }, child);
    assert!(libc::WIFEXITED(status), "the work crashed: {status}");
    let code = libc::WEXITSTATUS(status);
    assert!(matches!(code, 0 | KILLED), "the work ended with {code}");

    code == KILLED
}

fn die(plan: &Plan) -> ! {
    if plan.disk.loses_unflushed {
        for lost in plan.unflushed.iter().filter(|path| path.exists()) {
            File::create(lost).expect("empty a file that was not flushed");
        }
    }

    unsafe { libc::_exit(KILLED) }
}

pub(crate) fn armed() -> bool {
    PLAN.with_borrow(Option::is_some)
}

pub(crate) fn step() {
    with_plan(|plan| {
        if plan.left == Some(plan.done) {
            die(plan);
        }

        plan.done += 1;
    });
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
