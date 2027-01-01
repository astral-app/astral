use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use super::build::Built;
use super::source::Mutant;

const SLOWER: u32 = 5;
const LEAST_LIMIT: Duration = Duration::from_secs(10);
const LONGEST: Duration = Duration::from_secs(300);

#[derive(Debug)]
struct Test {
    name: String,
    took: Duration,
}

/// What the tests made of one mistake.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Caught,
    TimedOut,
    Missed,
    /// No test runs the function at all.
    NeverRun,
    Refused,
    /// The code is outside every function that can hold it, such as a constant.
    Elsewhere,
    /// The time for this run was up.
    Untested,
}

fn run(built: &Built, test: &str, limit: Duration, variable: (&str, &str)) -> Option<ExitStatus> {
    let mut child = Command::new(&built.program)
        .args(["--exact", test, "--nocapture"])
        .current_dir(&built.folder)
        .env("CARGO_MANIFEST_DIR", &built.folder)
        .env("NEXTEST", "1")
        .env(variable.0, variable.1)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let began = Instant::now();
    let mut pause = Duration::from_millis(2);

    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }

        if began.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();

            return None;
        }

        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(50));
    }
}

/// Runs work for every item on a few threads, in order of the items.
fn spread<T: Sync, R: Send>(items: &[T], jobs: usize, work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(items.len()));

    std::thread::scope(|scope| {
        for _ in 0..jobs.max(1) {
            scope.spawn(|| {
                while let Some((index, item)) = {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    items.get(index).map(|item| (index, item))
                } {
                    let result = work(item);
                    done.lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .push((index, result));
                }
            });
        }
    });

    let mut done = done
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    done.sort_by_key(|(index, _)| *index);

    done.into_iter().map(|(_, result)| result).collect()
}

fn names(built: &Built) -> Result<Vec<String>, String> {
    let output = Command::new(&built.program)
        .args(["--list", "--format", "terse"])
        .current_dir(&built.folder)
        .output()
        .map_err(|error| error.to_string())?;

    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.strip_suffix(": test").map(str::to_owned))
        .collect())
}

/// The tests that pass with the code as it is, and which of them run each function, quickest first.
struct Coverage {
    tests: Vec<Test>,
    reaching: BTreeMap<u32, Vec<usize>>,
}

fn cover(built: &Built, notes: &Path, jobs: usize) -> Result<Coverage, String> {
    let names = names(built)?;
    let numbered: Vec<(usize, &String)> = names.iter().enumerate().collect();
    let results = spread(&numbered, jobs, |(index, name)| {
        let note = notes.join(index.to_string());
        let began = Instant::now();
        let status = run(
            built,
            name,
            LONGEST,
            ("ASTRAL_MUTANTS_REACHED", &note.to_string_lossy()),
        );
        let reached: Vec<u32> = std::fs::read_to_string(&note)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.parse().ok())
            .collect();

        (
            status.is_some_and(|status| status.success()),
            began.elapsed(),
            reached,
        )
    });
    let mut tests = Vec::new();
    let mut reaching: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut failed = Vec::new();

    for (name, (passed, took, reached)) in names.into_iter().zip(results) {
        if !passed {
            failed.push(name);
            continue;
        }

        for first in reached {
            reaching.entry(first).or_default().push(tests.len());
        }

        tests.push(Test { name, took });
    }

    for tests_of_one in reaching.values_mut() {
        tests_of_one.sort_by_key(|index| tests[*index].took);
    }

    eprintln!("{} tests pass without a mistake", tests.len());

    if !failed.is_empty() {
        eprintln!("left out, as they fail without one: {}", failed.join(", "));
    }

    Ok(Coverage { tests, reaching })
}

fn judge(built: &Built, coverage: &Coverage, tests: &[usize], mutant: &Mutant) -> Verdict {
    let id = mutant.id.to_string();

    for index in tests {
        let test = &coverage.tests[*index];
        let limit = (test.took * SLOWER).max(LEAST_LIMIT);

        match run(built, &test.name, limit, ("ASTRAL_MUTANT", &id)) {
            None => return Verdict::TimedOut,
            Some(status) if !status.success() => return Verdict::Caught,
            Some(_) => {}
        }
    }

    Verdict::Missed
}

/// Makes each mistake in turn and runs only the tests that reach it, until one notices.
pub fn all(
    built: &Built,
    mutants: &[Mutant],
    notes: &Path,
    jobs: usize,
    until: Instant,
) -> Result<Vec<Verdict>, String> {
    let coverage = cover(built, notes, jobs)?;

    Ok(spread(mutants, jobs, |mutant| {
        if built.refused.contains(&mutant.id) {
            return Verdict::Refused;
        }

        let Some(first) = built.reported_as.get(&mutant.id) else {
            return Verdict::Elsewhere;
        };

        match coverage.reaching.get(first) {
            None => Verdict::NeverRun,
            Some(_) if Instant::now() > until => Verdict::Untested,
            Some(tests) => judge(built, &coverage, tests, mutant),
        }
    }))
}
