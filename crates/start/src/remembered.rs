//! Remembers which tests passed and what each one read, so a test only runs again when its program or one of
//! those files changed. Cargo starts every test through `astral-start remembered`, which looks the test up first.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::os::unix::fs::MetadataExt as _;
use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use sha2::{Digest, Sha256};

use crate::repo;

/// The folder that keeps the records, and switches all of this on.
const FOLDER: &str = "ASTRAL_PASSED_TESTS";

/// `check` runs what would be skipped too, and complains when such a test fails.
const MODE: &str = "ASTRAL_PASSED_TESTS_MODE";

const RUN: &str = "ASTRAL_PASSED_TESTS_RUN";
pub const COMMAND: &str = "remembered";

/// Settings of the whole run that no test may depend on.
const OF_THE_RUN: [&str; 6] = [FOLDER, MODE, RUN, RUNNER, "ASTRAL_BASE", "ASTRAL_FULL"];

const RUNNER: &str = "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER";
const TRACER: [&str; 6] = ["-f", "-qq", "-y", "--seccomp-bpf", "-e", "trace=%file"];

/// Changes whenever a record of an older astral-start must not count any more.
const FORMAT: &str = "2";

const KEPT_FOR: Duration = Duration::from_hours(24 * 14);
const SLOW: Duration = Duration::from_secs(3);
const MOST_TIMES: usize = 9;
const TIMES: &str = "times";
/// What the records of a test program are called, so they can be looked up before any test starts.
const PROGRAMS: &str = "programs";
const RECORDS: &str = "tests";
const FIRST: &str = "first.toml";
/// From how many seconds on a test starts before shorter ones, and how soon.
const PRIORITIES: [(u64, i32); 4] = [(60, 100), (20, 75), (8, 50), (3, 25)];
const ABSENT: &str = "absent";
const FOLDER_THERE: &str = "folder";
const BECAUSE: &str = "because";
const NEW_PROGRAM: &str = "a new or rebuilt test program";
const MOST_REASONS: usize = 5;

const WRITES: [&str; 12] = [
    "mkdir",
    "mkdirat",
    "rename",
    "renameat",
    "renameat2",
    "symlink",
    "symlinkat",
    "link",
    "linkat",
    "unlink",
    "unlinkat",
    "rmdir",
];

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

fn digest(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// What the files of a checkout hold, without reading the ones Git knows.
pub struct Checkout {
    root: PathBuf,
    folder: PathBuf,
    blobs: HashMap<String, String>,
    commit: String,
    seen: RefCell<HashMap<String, String>>,
}

impl Checkout {
    /// Reads `<blob> <path>` lines, the first of which is the commit's tree.
    pub fn new(root: &Path, folder: &Path, index: &str) -> Self {
        let mut lines = index.lines();

        Self {
            root: root.to_owned(),
            folder: folder.to_owned(),
            commit: lines.next().unwrap_or_default().to_owned(),
            blobs: lines
                .filter_map(|line| line.split_once(' '))
                .map(|(blob, path)| (path.to_owned(), blob.to_owned()))
                .collect(),
            seen: RefCell::default(),
        }
    }

    /// The digest of a file, which only a change of the file works out again.
    fn file(&self, path: &Path) -> Option<String> {
        let metadata = path.metadata().ok()?;
        let stamp = format!(
            "{} {} {} {}",
            metadata.ino(),
            metadata.len(),
            metadata.mtime(),
            metadata.mtime_nsec()
        );
        let kept = self
            .folder
            .join("digests")
            .join(digest(path.as_os_str().as_encoded_bytes()));

        if let Ok(text) = std::fs::read_to_string(&kept)
            && let Some((known, found)) = text.split_once('\n')
            && known == stamp
        {
            return Some(found.to_owned());
        }

        let found = digest(&std::fs::read(path).ok()?);
        replace(&kept, &format!("{stamp}\n{found}"));

        Some(found)
    }

    /// Tells two versions of a path apart: a file by what it holds, a folder by being there, and a path that
    /// ends in `/` by the names in that folder.
    pub fn state(&self, relative: &str) -> String {
        if relative == ".git" || relative.starts_with(".git/") {
            return self.commit.clone();
        }

        if let Some(blob) = self.blobs.get(relative) {
            return blob.clone();
        }

        let listed = relative.strip_suffix('/');
        let path = self.root.join(listed.unwrap_or(relative));

        let Ok(metadata) = path.metadata() else {
            return ABSENT.to_owned();
        };

        if metadata.is_dir() && listed.is_none() {
            return FOLDER_THERE.to_owned();
        }

        if metadata.is_dir() {
            let names: BTreeSet<Vec<u8>> = std::fs::read_dir(&path)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.file_name().as_encoded_bytes().to_vec())
                .collect();

            return digest(&names.into_iter().collect::<Vec<_>>().join(&0));
        }

        self.file(&path).unwrap_or_else(|| ABSENT.to_owned())
    }

    /// [`Self::state`], worked out once for all records that name the path.
    fn state_once(&self, relative: &str) -> String {
        if let Some(state) = self.seen.borrow().get(relative) {
            return state.clone();
        }

        let state = self.state(relative);
        self.seen
            .borrow_mut()
            .insert(relative.to_owned(), state.clone());

        state
    }

    fn relative(&self, path: &Path) -> Option<String> {
        let mut clean = PathBuf::new();

        for part in path.components() {
            match part {
                Component::ParentDir => {
                    clean.pop();
                }
                Component::CurDir => {}
                _ => clean.push(part),
            }
        }

        clean
            .strip_prefix(&self.root)
            .ok()
            .map(|path| path.to_string_lossy().into_owned())
    }
}

/// Writes a file that other tests may read at the same time.
fn replace(path: &Path, text: &str) {
    let staged = path.with_extension(format!("{}.new", std::process::id()));

    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    if std::fs::write(&staged, text).is_ok() && std::fs::rename(&staged, path).is_err() {
        let _ = std::fs::remove_file(&staged);
    }
}

/// The quoted texts of a traced call, such as the two paths of a rename.
fn quoted(call: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut bytes = call.bytes().peekable();

    while let Some(byte) = bytes.next() {
        if byte != b'"' {
            continue;
        }

        let mut text = Vec::new();

        while let Some(byte) = bytes.next() {
            match byte {
                b'"' => break,
                b'\\' => {
                    let mut value = 0_u32;
                    let mut digits = 0;

                    while digits < 3
                        && let Some(digit) = bytes.next_if(|byte| (b'0'..=b'7').contains(byte))
                    {
                        value = value * 8 + u32::from(digit - b'0');
                        digits += 1;
                    }

                    if digits > 0 {
                        text.push(u8::try_from(value).unwrap_or(b'?'));
                    } else if let Some(escaped) = bytes.next() {
                        text.push(match escaped {
                            b'n' => b'\n',
                            b't' => b'\t',
                            other => other,
                        });
                    }
                }
                other => text.push(other),
            }
        }

        found.push(String::from_utf8_lossy(&text).into_owned());
    }

    found
}

/// The paths in the checkout that a traced test looked at and did not make itself. A folder whose names it may
/// have read ends in `/`.
pub fn paths_read(trace: &str, checkout: &Checkout, started_in: &Path) -> BTreeSet<String> {
    let mut read = BTreeSet::new();
    let mut made: Vec<String> = Vec::new();

    for line in trace.lines() {
        let call = line
            .split_once(' ')
            .filter(|(process, _)| process.bytes().all(|byte| byte.is_ascii_digit()))
            .map_or(line, |(_, call)| call)
            .trim_start();

        let Some((name, arguments)) = call.split_once('(') else {
            continue;
        };

        if name.contains(' ') {
            continue;
        }

        let folder = arguments
            .split_once('<')
            .filter(|(before, _)| !before.contains('"'))
            .and_then(|(_, rest)| rest.split_once('>'))
            .map_or_else(
                || started_in.to_owned(),
                |(folder, _)| PathBuf::from(folder),
            );

        let paths = quoted(arguments);
        let takes = if WRITES.contains(&name) { 2 } else { 1 };
        let makes = WRITES.contains(&name)
            || arguments.contains("O_CREAT")
                && (arguments.contains("O_EXCL") || arguments.contains("O_TRUNC"));

        for path in paths.iter().take(takes) {
            let Some(path) = checkout.relative(&folder.join(path)) else {
                continue;
            };

            let is_made = made.iter().any(|made| {
                path.strip_prefix(made.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            });

            if is_made {
                continue;
            }

            if makes && !read.contains(&path) {
                made.push(path);
            } else if arguments.contains("O_DIRECTORY") {
                read.insert(format!("{path}/"));
            } else {
                read.insert(path);
            }
        }
    }

    read
}

/// What a test needs to have passed before: its program, its name and the settings it may ask for.
fn key(program: &str, arguments: &[String]) -> String {
    let settings: BTreeMap<String, String> = std::env::vars()
        .filter(|(name, _)| name.starts_with("ASTRAL_") || name == "CI")
        .filter(|(name, _)| !OF_THE_RUN.contains(&name.as_str()))
        .collect();

    digest(format!("{FORMAT}\n{program}\n{arguments:?}\n{settings:?}").as_bytes())
}

pub fn record(checkout: &Checkout, paths: &BTreeSet<String>) -> String {
    paths.iter().fold(String::new(), |mut text, path| {
        let _ = writeln!(text, "{} {path}", checkout.state(path));
        text
    })
}

/// The first path that no longer is what the record says.
pub fn changed(checkout: &Checkout, record: &str) -> Option<String> {
    first_changed(record, |path| checkout.state(path))
}

fn first_changed(record: &str, state_now: impl Fn(&str) -> String) -> Option<String> {
    record
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find(|(state, path)| state_now(path) != *state)
        .map(|(_, path)| path.to_owned())
}

fn note(run: &Path, line: &str) {
    append(&run.join("log"), line);
}

/// Adds a line to a file that other tests may add to at the same time.
fn append(path: &Path, line: &str) {
    use std::io::Write as _;

    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(format!("{line}\n").as_bytes()));

    if let Err(error) = written {
        eprintln!("astral-start: Failed to note a test: {error}");
    }
}

/// Starts the time a record is kept for again.
fn keep(path: &Path) {
    if let Ok(file) = std::fs::File::open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

/// What a test is called in the list of times.
fn title(program: &Path, name: &str) -> String {
    let crate_name = program
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.rsplit_once('-'))
        .map_or("", |(name, _)| name);

    format!("{crate_name} {name}")
}

/// A test program as `cargo nextest list` names it.
pub struct Program {
    pub id: String,
    pub path: PathBuf,
}

/// Reads the programs out of what `cargo nextest list --list-type binaries-only` printed.
pub fn programs(listed: &str) -> Result<Vec<Program>, String> {
    let listed: serde_json::Value = serde_json::from_str(listed)
        .map_err(|error| format!("Failed to read the list of test programs: {error}"))?;

    Ok(listed["rust-binaries"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(id, program)| {
            Some(Program {
                id: id.clone(),
                path: PathBuf::from(program["binary-path"].as_str()?),
            })
        })
        .collect())
}

/// The tests of a program that passed before with the same files.
fn known_tests(checkout: &Checkout, binary: &str) -> BTreeSet<String> {
    let program = checkout.folder.join(PROGRAMS).join(binary);
    let listed = std::fs::read_to_string(&program).unwrap_or_default();
    keep(&program);

    listed
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter(|(key, _)| {
            let kept = checkout.folder.join(RECORDS).join(key);
            let holds = std::fs::read_to_string(&kept).is_ok_and(|record| {
                first_changed(&record, |path| checkout.state_once(path)).is_none()
            });

            if holds {
                keep(&kept);
            }

            holds
        })
        .map(|(_, name)| name.to_owned())
        .collect()
}

fn any_of<'a>(names: impl Iterator<Item = &'a str>) -> String {
    names
        .map(|name| format!("test(={name})"))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// A nextest configuration that leaves the known tests out and starts the slowest of the others first.
pub fn configuration(known: &BTreeMap<String, BTreeSet<String>>, times: &str) -> String {
    let skipped: Vec<String> = known
        .iter()
        .filter(|(_, names)| !names.is_empty())
        .map(|(id, names)| {
            format!(
                "(binary_id(={id}) & ({}))",
                any_of(names.iter().map(String::as_str))
            )
        })
        .collect();

    let mut text = String::new();

    if !skipped.is_empty() {
        let _ = writeln!(
            text,
            "[profile.default]\ndefault-filter = {:?}",
            format!("not ({})", skipped.join(" | "))
        );
    }

    let times = read_times(times);
    let mut below = u64::MAX;

    for (seconds, priority) in PRIORITIES {
        let from = seconds * 1000;
        let slow: BTreeSet<&str> = times
            .iter()
            .filter(|(_, times)| usual(times).is_some_and(|usual| (from..below).contains(&usual)))
            .filter_map(|(title, _)| title.split_once(' ').map(|(_, name)| name))
            .collect();
        below = from;

        if !slow.is_empty() {
            let _ = writeln!(
                text,
                "\n[[profile.default.overrides]]\nfilter = {:?}\npriority = {priority}",
                any_of(slow.into_iter())
            );
        }
    }

    text
}

fn test_name(arguments: &[String]) -> Option<&str> {
    let is_one_test = arguments.iter().any(|argument| argument == "--exact");

    arguments
        .iter()
        .find(|argument| !argument.starts_with('-'))
        .filter(|_| is_one_test)
        .map(String::as_str)
}

/// Runs one test program for Cargo, unless the same test passed before with the same files.
pub fn run(arguments: &[String]) -> Result<i32, String> {
    let (program, arguments) = arguments.split_first().ok_or("no test program")?;
    let plain = || -> String { Command::new(program).args(arguments).exec().to_string() };

    let (Some(name), Some(folder), Some(run)) = (
        test_name(arguments),
        std::env::var_os(FOLDER).map(PathBuf::from),
        std::env::var_os(RUN).map(PathBuf::from),
    ) else {
        return Err(plain());
    };

    let Ok(index) = std::fs::read_to_string(run.join("index")) else {
        return Err(plain());
    };

    let checkout = Checkout::new(&repo::root()?, &folder, &index);

    let Some(binary) = checkout.file(Path::new(program)) else {
        return Err(plain());
    };

    let title = title(Path::new(program), name);
    let key = key(&binary, arguments);
    let kept = folder.join(RECORDS).join(&key);
    let reason = std::fs::read_to_string(&kept).map_or_else(
        |_| Some(NEW_PROGRAM.to_owned()),
        |record| changed(&checkout, &record),
    );
    let known = reason.is_none();

    if known && std::env::var(MODE).as_deref() != Ok("check") {
        keep(&kept);
        note(&run, &format!("known 0 {title}"));
        return Ok(0);
    }

    if let Some(reason) = reason {
        note(&run, &format!("{BECAUSE} 0 {reason}"));
    }

    let trace = run.join(format!("{}.trace", std::process::id()));
    let started_in = std::env::current_dir().map_err(|error| error.to_string())?;
    let started = Instant::now();
    let mut traced = Command::new("strace");

    for name in OF_THE_RUN {
        traced.env_remove(name);
    }

    let status = traced
        .args(TRACER)
        .arg("-o")
        .arg(&trace)
        .arg("--")
        .arg(program)
        .args(arguments)
        .status()
        .map_err(|error| format!("strace: {error}"))?;
    let took = started.elapsed().as_millis();
    let passed = status.success();

    let outcome = match (passed, known) {
        (true, true) => "agrees",
        (true, false) => "passed",
        (false, true) => "wrong",
        (false, false) => "failed",
    };

    note(&run, &format!("{outcome} {took} {title}"));

    if passed && let Ok(bytes) = std::fs::read(&trace) {
        let paths = paths_read(&String::from_utf8_lossy(&bytes), &checkout, &started_in);
        replace(&kept, &record(&checkout, &paths));
        append(
            &folder.join(PROGRAMS).join(&binary),
            &format!("{key} {name}"),
        );
    }

    let _ = std::fs::remove_file(&trace);

    Ok(status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or(0)))
}

/// The index of the checkout: its tree, then the blob of every file nobody touched since.
fn index() -> Result<String, String> {
    let touched: BTreeSet<String> = repo::git(&["diff-files", "--name-only"])?
        .lines()
        .map(str::to_owned)
        .collect();
    let mut text = format!("{}\n", repo::git(&["rev-parse", "HEAD^{tree}"])?.trim());

    for line in repo::git(&["ls-files", "--stage"])?.lines() {
        let Some((stage, path)) = line.split_once('\t') else {
            continue;
        };

        let blob = stage.split(' ').nth(1).unwrap_or_default();

        if !touched.contains(path) {
            let _ = writeln!(text, "{blob} {path}");
        }
    }

    Ok(text)
}

fn can_trace() -> bool {
    Command::new("strace")
        .args(TRACER)
        .args(["-o", "/dev/null", "--", "true"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn forget_old(folder: &Path) {
    let old = |path: &Path| {
        path.metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age > KEPT_FOR)
    };

    for part in [RECORDS, PROGRAMS, "digests"] {
        for entry in std::fs::read_dir(folder.join(part))
            .into_iter()
            .flatten()
            .flatten()
        {
            if old(&entry.path()) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// How long each test took the last few times.
type Times = BTreeMap<String, Vec<u64>>;

fn read_times(text: &str) -> Times {
    text.lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(times, name)| {
            let times = times.split(' ').filter_map(|time| time.parse().ok());
            (name.to_owned(), times.collect())
        })
        .collect()
}

fn usual(times: &[u64]) -> Option<u64> {
    let mut sorted = times.to_vec();
    sorted.sort_unstable();

    sorted.get(sorted.len() / 2).copied()
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub known: usize,
    /// Tests that ran although they were known, and passed again.
    pub agreed: usize,
    pub ran: usize,
    /// Tests that failed although a skipping run would have counted them as passed.
    pub wrong: Vec<String>,
    /// Tests that took twice their usual time or more, and new ones that are slow from the start.
    pub slower: Vec<String>,
    /// Why tests ran again, the most common reason first.
    pub reasons: Vec<(String, usize)>,
    pub times: String,
}

/// Sums up a run's log, and adds its times to the ones from before.
pub fn report(log: &str, before: &str) -> Report {
    let mut times = read_times(before);
    let mut report = Report::default();
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();

    for line in log.lines() {
        let mut words = line.splitn(3, ' ');

        let (Some(outcome), Some(took), Some(name)) = (
            words.next(),
            words.next().and_then(|took| took.parse::<u64>().ok()),
            words.next(),
        ) else {
            continue;
        };

        if outcome == "known" {
            report.known += 1;
            continue;
        }

        if outcome == BECAUSE {
            *reasons.entry(name.to_owned()).or_default() += 1;
            continue;
        }

        report.ran += 1;
        report.agreed += usize::from(outcome == "agrees");

        if outcome == "wrong" {
            report.wrong.push(name.to_owned());
        }

        let earlier = times.entry(name.to_owned()).or_default();
        let is_slow = u128::from(took) >= SLOW.as_millis();

        match usual(earlier) {
            Some(usual) if is_slow && took >= usual * 2 => report
                .slower
                .push(format!("{name}: {took} ms, usually {usual} ms")),
            None if is_slow => report.slower.push(format!("{name}: {took} ms, new")),
            _ => {}
        }

        earlier.push(took);

        if earlier.len() > MOST_TIMES {
            earlier.remove(0);
        }
    }

    report.reasons = reasons.into_iter().collect();
    report
        .reasons
        .sort_by_key(|(_, count)| std::cmp::Reverse(*count));

    for (name, times) in times {
        let times: Vec<String> = times.iter().map(u64::to_string).collect();
        let _ = writeln!(report.times, "{}\t{name}", times.join(" "));
    }

    report
}

pub struct Session {
    folder: PathBuf,
    run: PathBuf,
}

impl Session {
    /// Has Cargo ask for every test whether it passed before, where a folder for that exists and tracing works.
    pub fn start() -> Result<Option<Self>, String> {
        let Some(folder) = std::env::var_os(FOLDER).map(PathBuf::from) else {
            return Ok(None);
        };

        if !can_trace() {
            println!("remembered tests: strace does not work here, so every test runs");
            return Ok(None);
        }

        forget_old(&folder);
        let run = std::env::temp_dir().join(format!("astral-tests-{}", std::process::id()));
        std::fs::create_dir_all(&run).map_err(|error| error.to_string())?;
        std::fs::write(run.join("index"), index()?).map_err(|error| error.to_string())?;

        Ok(Some(Self { folder, run }))
    }

    pub fn variables(&self) -> Result<Vec<(String, String)>, String> {
        let program = std::env::current_exe().map_err(|error| error.to_string())?;

        Ok(vec![
            (
                RUNNER.to_owned(),
                format!("{} {COMMAND}", repo::text(&program)),
            ),
            (RUN.to_owned(), repo::text(&self.run)),
        ])
    }

    /// Looks up all tests of these programs at once and writes the configuration `cargo nextest run` takes.
    pub fn plan(&self, listed: &str) -> Result<PathBuf, String> {
        let index = std::fs::read_to_string(self.run.join("index"))
            .map_err(|error| format!("Failed to read the index: {error}"))?;
        let checkout = Checkout::new(&repo::root()?, &self.folder, &index);
        let checks_again = std::env::var(MODE).as_deref() == Ok("check");
        let mut known = BTreeMap::new();

        for program in programs(listed)?.iter().filter(|_| !checks_again) {
            let Some(binary) = checkout.file(&program.path) else {
                continue;
            };

            let names = known_tests(&checkout, &binary);

            for name in &names {
                note(
                    &self.run,
                    &format!("known 0 {}", title(&program.path, name)),
                );
            }

            known.insert(program.id.clone(), names);
        }

        let times = std::fs::read_to_string(self.folder.join(TIMES)).unwrap_or_default();
        let path = self.run.join(FIRST);
        std::fs::write(&path, configuration(&known, &times))
            .map_err(|error| format!("Failed to write {}: {error}", path.display()))?;

        Ok(path)
    }

    /// Says how many tests were known, which ones got slower and which ones were skipped wrongly.
    pub fn finish(&self) -> Result<(), String> {
        let log = std::fs::read_to_string(self.run.join("log")).unwrap_or_default();
        let times = self.folder.join(TIMES);
        let report = report(&log, &std::fs::read_to_string(&times).unwrap_or_default());
        replace(&times, &report.times);
        let _ = std::fs::remove_dir_all(&self.run);

        let mut text = format!(
            "Tests skipped because they passed before with the same files: {}. Tests run: {}, {} of them only to check that.\n",
            report.known, report.ran, report.agreed
        );

        for (reason, count) in report.reasons.iter().take(MOST_REASONS) {
            let _ = writeln!(text, "- {count} ran because of {reason}");
        }

        for line in &report.slower {
            let _ = writeln!(text, "- Slower: {line}");
        }

        for name in &report.wrong {
            let _ = writeln!(text, "- Would have been skipped, but fails: {name}");
        }

        print!("{text}");

        if let Some(summary) = std::env::var_os("GITHUB_STEP_SUMMARY") {
            use std::io::Write as _;

            let _ = std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(summary)
                .and_then(|mut file| file.write_all(text.as_bytes()));
        }

        if report.wrong.is_empty() {
            Ok(())
        } else {
            Err("a remembered test fails; what it reads is not fully known".to_owned())
        }
    }
}
