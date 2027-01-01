use crate::flags::environment;
use crate::repo::{self, strings};
use crate::{build_budget, changes, objc_calls, remembered, rust_exports, rust_magic, unit_tests};

/// Everything `astral lint --only rust` looks at.
pub fn lint() -> Result<(), String> {
    objc_calls::check_all()?;
    check_code()?;
    rust_magic::check_all()?;
    rust_exports::check_all()?;
    unit_tests::check_all()
}

pub fn check_code() -> Result<(), String> {
    let root = repo::path(&[]);
    repo::run(&root, "cargo", &strings(&["fmt", "--all", "--check"]))?;

    let changed = changes::changed_files();

    if repo::has_command("cargo-machete") {
        unused_dependencies(&root)?;
    }

    let dependencies_changed = changes::dependencies_changed(changed.as_deref());

    let generated_files_follow = dependabot_update();

    if dependencies_changed && !generated_files_follow && repo::has_command("cargo-hakari") {
        repo::run(&root, "cargo", &strings(&["hakari", "generate", "--diff"]))?;
        repo::run(
            &root,
            "cargo",
            &strings(&["hakari", "manage-deps", "--dry-run"]),
        )?;
    }

    if dependencies_changed && repo::has_command("cargo-deny") {
        supply_chain(&root)?;
    }

    let scope = match changed.as_deref() {
        Some(files) => changes::affected_packages(files)?,
        None => None,
    };

    clippy(&root, scope.as_deref())
}

/// Dependabot can't refresh the workspace crate; `dependabot-merge.yml` does it on main after
/// merging.
fn dependabot_update() -> bool {
    std::env::var("GITHUB_ACTOR").is_ok_and(|actor| actor == "dependabot[bot]")
}

fn unused_dependencies(root: &std::path::Path) -> Result<(), String> {
    // Run the binary directly: through mbx, cargo-machete takes the `machete` subcommand word
    // for a folder to scan and fails on it.
    let arguments = changes::dependency_audit_folders()?;

    repo::run(root, "cargo-machete", &arguments)
        .map_err(|error| format!("unused dependencies; remove them or list them under [package.metadata.cargo-machete] ignored: {error}"))
}

fn supply_chain(root: &std::path::Path) -> Result<(), String> {
    repo::run(
        root,
        "cargo-deny",
        &strings(&["--log-level", "error", "check"]),
    )
    .map_err(|error| {
        format!(
            "cargo-deny found an advisory, license, ban or source problem; see deny.toml: {error}"
        )
    })
}

/// Checks need no code generator, and Cargo with the build cache reuses far more of them than Whizzler does.
fn clippy(root: &std::path::Path, packages: Option<&[String]>) -> Result<(), String> {
    let mut arguments = strings(&[
        "clippy",
        "--quiet",
        "--all-targets",
        "--config",
        "build.warnings=\"deny\"",
    ]);

    match packages {
        Some([]) => {
            println!("clippy: no Rust crate changed");
            return Ok(());
        }
        Some(names) => {
            println!("clippy: {}", names.join(", "));

            for name in names {
                arguments.extend(strings(&["--package", name]));
            }
        }
        None => arguments.push("--workspace".to_owned()),
    }

    arguments.extend(strings(&["--", "-D", "warnings"]));

    repo::run(root, "cargo", &arguments)
}

pub enum TestArchive {
    Write(String),
    Read(String),
}

pub fn test_archive(value: &str) -> Option<TestArchive> {
    match value.split_once(':')? {
        ("write", path) if !path.is_empty() => Some(TestArchive::Write(path.to_owned())),
        ("read", path) if !path.is_empty() => Some(TestArchive::Read(path.to_owned())),
        _ => None,
    }
}

fn require_nextest() -> Result<(), String> {
    if repo::has_command("cargo-nextest") {
        return Ok(());
    }

    Err(
        "the Rust tests share one binary per crate and need cargo-nextest to run each test in its own process: cargo install cargo-nextest --locked"
            .into(),
    )
}

const EVERY_NIGHTLY_TEST: &str = "ASTRAL_NIGHTLY_TESTS";
const WITHOUT_NIGHTLY_TESTS: &str = "not test(/(^|::)nightly_/)";

fn run_filter(nightly: bool, selected: Option<&str>) -> Vec<String> {
    let filters: Vec<String> = selected
        .map(|filter| format!("({filter})"))
        .into_iter()
        .chain((!nightly).then(|| WITHOUT_NIGHTLY_TESTS.to_owned()))
        .collect();

    if filters.is_empty() {
        Vec::new()
    } else {
        vec!["--filterset".to_owned(), filters.join(" & ")]
    }
}

/// A change can touch only crates without tests, such as the iOS tweak, or leave one part of a split run empty.
fn run_options(arguments: &mut Vec<String>, selected: Option<&str>) {
    arguments.extend(strings(&[
        "--no-fail-fast",
        "--no-tests",
        "pass",
        "--status-level",
        "slow",
    ]));
    arguments.extend(run_filter(
        std::env::var(EVERY_NIGHTLY_TEST).as_deref() == Ok("1"),
        selected,
    ));

    if let Some(partition) = test_partition() {
        arguments.extend(["--partition".to_owned(), format!("hash:{partition}")]);
    }
}

fn test_from_archive(root: &std::path::Path, archive: &str) -> Result<(), String> {
    if !std::path::Path::new(archive).is_file() {
        println!("nextest: no test archive at {archive}; no Rust crate changed");
        return Ok(());
    }

    let unpacked = std::path::Path::new(archive).with_file_name("unpacked");
    std::fs::create_dir_all(&unpacked)
        .map_err(|error| format!("Failed to make {}: {error}", unpacked.display()))?;

    let mut arguments = strings(&[
        "nextest",
        "run",
        "--archive-file",
        archive,
        "--extract-to",
        &repo::text(&unpacked),
        "--extract-overwrite",
        "--workspace-remap",
        &repo::text(root),
    ]);
    let selected = std::fs::read_to_string(filter_beside(archive)).ok();
    run_options(&mut arguments, selected.as_deref());
    repo::run(root, "cargo-nextest", &arguments)
}

const FILTER_FILE: &str = "selected-tests";

fn filter_beside(archive: &str) -> std::path::PathBuf {
    std::path::Path::new(archive).with_file_name(FILTER_FILE)
}

fn store_filter(archive: &str, filter: &str) -> Result<(), String> {
    let path = filter_beside(archive);

    std::fs::write(&path, filter)
        .map_err(|error| format!("Failed to write {}: {error}", path.display()))
}

fn selected_tests() -> Result<Option<changes::SelectedTests>, String> {
    changes::changed_files().map_or(Ok(None), |files| changes::affected_tests(&files))
}

const TIMINGS: &str = "--timings";

/// Compiles the tests `cargo nextest run` would with these arguments, and lists their programs.
fn listed_programs(root: &std::path::Path, run: &[String]) -> Result<String, String> {
    let mut arguments = strings(&[
        "nextest",
        "list",
        "--list-type",
        "binaries-only",
        "--message-format",
        "json",
    ]);
    arguments.extend(run.iter().skip(2).cloned());

    let listed = repo::cached_command("whizzler")
        .args(&arguments)
        .current_dir(root)
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(|error| format!("whizzler nextest list: {error}"))?;

    if !listed.status.success() {
        return Err(format!("whizzler nextest list: {}", listed.status));
    }

    Ok(String::from_utf8_lossy(&listed.stdout).into_owned())
}

/// Compiles and runs the Rust tests a change can break, or only one of the two when `ASTRAL_TEST_ARCHIVE` names an archive.
pub fn test() -> Result<(), String> {
    let root = repo::path(&[]);
    let archive = test_archive(&environment("ASTRAL_TEST_ARCHIVE"));

    require_nextest()?;

    if let Some(TestArchive::Read(path)) = &archive {
        return test_from_archive(&root, path);
    }

    let mut arguments = Vec::new();

    let selected = selected_tests()?;
    let scope = selected.as_ref().map(changes::SelectedTests::packages);
    let filterset = selected
        .as_ref()
        .and_then(|selected| selected.filterset.as_deref());

    let timed = archive.is_some() || std::env::var_os("CI").is_some();

    match &archive {
        Some(TestArchive::Write(path)) => {
            arguments.extend(strings(&["nextest", "archive", "--archive-file", path]));
        }
        _ => arguments.extend(strings(&["nextest", "run"])),
    }

    if timed {
        arguments.push(TIMINGS.to_owned());
    }

    match scope.as_deref() {
        Some([]) => {
            println!("nextest: no Rust crate changed");
            return Ok(());
        }
        Some(names) => {
            println!(
                "nextest: {}",
                selected
                    .as_ref()
                    .map(changes::SelectedTests::describe)
                    .unwrap_or_default()
            );

            for name in names {
                arguments.extend(strings(&["--package", name]));
            }
        }
        None => arguments.push("--workspace".to_owned()),
    }

    let session = if archive.is_none() {
        remembered::Session::start()?
    } else {
        None
    };

    if let Some(session) = &session {
        let plan = session.plan(&listed_programs(&root, &arguments)?)?;
        arguments.retain(|argument| argument != TIMINGS);
        arguments.extend([
            "--tool-config-file".to_owned(),
            format!("astral:{}", repo::text(&plan)),
        ]);
    }

    match (&archive, filterset) {
        (Some(TestArchive::Write(path)), Some(filter)) => store_filter(path, filter)?,
        (Some(_), _) => {}
        (None, _) => run_options(&mut arguments, filterset),
    }

    let variables = session
        .as_ref()
        .map_or_else(|| Ok(Vec::new()), remembered::Session::variables)?;
    let environment: Vec<(&str, &str)> = variables
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let tested = repo::run_with_env(&root, &environment, "whizzler", &arguments);

    if let Some(session) = session {
        session.finish().and(tested)?;
    } else {
        tested?;
    }

    if timed {
        build_budget::check(&root, &root.join("target"))?;
    }

    Ok(())
}

fn test_partition() -> Option<String> {
    let partition = std::env::var("ASTRAL_TEST_PARTITION").ok()?;
    let (shard, total) = partition.split_once('/')?;
    let valid = shard.parse::<u32>().is_ok_and(|shard| shard > 0)
        && total.parse::<u32>().is_ok_and(|total| total > 0);
    valid.then_some(partition)
}
