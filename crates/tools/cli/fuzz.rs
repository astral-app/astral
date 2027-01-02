use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

use crate::files;
use crate::flags::Flags;
use crate::repo::{self, strings};

const SANITIZER_OPTIONS: &str = "detect_odr_violation=0";
const SHOWN_LINES: usize = 60;
const SHRINK_SECONDS: u32 = 120;

const SOURCE_SEEDS: [(&str, &[&str]); 1] = [(
    "pluto_compiler",
    &["crates/pluto/tests/corpus", "packages/addons/plugins"],
)];

fn source_seeds(target: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();

    for (_, folders) in SOURCE_SEEDS.iter().filter(|(name, _)| *name == target) {
        for folder in *folders {
            collect_sources(
                &repo::path(&folder.split('/').collect::<Vec<_>>()),
                &mut found,
            );
        }
    }

    found
}

fn collect_sources(folder: &std::path::Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            collect_sources(&path, found);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "lua" || extension == "pluto")
        {
            found.push(path);
        }
    }
}

fn targets(crate_root: &Path) -> Vec<String> {
    files::glob(&crate_root.join("fuzz_targets").join("*.rs"))
        .iter()
        .filter_map(|path| Some(path.file_stem()?.to_string_lossy().into_owned()))
        .collect()
}

fn seed_corpus(crate_root: &Path, target: &str, corpus: &Path) -> Result<(), String> {
    std::fs::create_dir_all(corpus).map_err(|error| error.to_string())?;
    let committed = files::glob(&crate_root.join("corpus").join(target).join("*"))
        .into_iter()
        .map(|seed| {
            let name = seed.file_name().unwrap_or_default().to_owned();
            (seed, PathBuf::from(name))
        });
    let sources = source_seeds(target)
        .into_iter()
        .enumerate()
        .map(|(index, seed)| (seed, PathBuf::from(format!("seed-{index}"))));

    for (seed, name) in committed.chain(sources) {
        let destination = corpus.join(name);

        if !destination.exists() {
            files::copy(&seed, &destination)?;
        }
    }

    Ok(())
}

fn host_triple(crate_root: &Path) -> Result<String, String> {
    repo::output(crate_root, "rustc", &strings(&["-vV"]))?
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .map(str::to_owned)
        .ok_or_else(|| "rustc names no host".to_owned())
}

fn build_targets(crate_root: &Path, only: Option<&str>) -> Result<PathBuf, String> {
    let host = host_triple(crate_root)?;
    let toolchain = format!("+{}", repo::toolchain()?);
    let mut arguments = strings(&[&toolchain, "fuzz", "build", "--target", &host]);
    arguments.extend(only.map(str::to_owned));
    repo::run(crate_root, "cargo", &arguments)?;

    let built = std::env::var_os("CARGO_TARGET_DIR")
        .filter(|folder| !folder.is_empty())
        .map_or_else(|| crate_root.join("target"), PathBuf::from);

    Ok(built.join(host).join("release"))
}

/// Replaces the kept input with the smallest one that still crashes, as far as that is found in time.
fn shrink(binary: &Path, crash: &Path, kept: &Path) {
    let _ = Command::new(binary)
        .arg("-minimize_crash=1")
        .arg(format!("-max_total_time={SHRINK_SECONDS}"))
        .arg(format!("-exact_artifact_path={}", repo::text(kept)))
        .arg(crash)
        .env("ASAN_OPTIONS", SANITIZER_OPTIONS)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Drops the inputs that reach nothing the others miss, and keeps them all when that fails.
fn shrink_corpus(binary: &Path, corpus: &Path) {
    let smaller = corpus.with_extension("smaller");

    if files::glob(&corpus.join("*")).is_empty() || std::fs::create_dir_all(&smaller).is_err() {
        return;
    }

    let merged = Command::new(binary)
        .args(["-merge=1", "-detect_leaks=0"])
        .arg(&smaller)
        .arg(corpus)
        .env("ASAN_OPTIONS", SANITIZER_OPTIONS)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());

    if merged && !files::glob(&smaller.join("*")).is_empty() {
        let _ = std::fs::remove_dir_all(corpus);
        let _ = std::fs::rename(&smaller, corpus);
    } else {
        let _ = std::fs::remove_dir_all(&smaller);
    }
}

/// The same input can crash several targets, whose files are named after it alone.
fn kept_name(target: &str, crash: &Path) -> String {
    let name = crash.file_name().unwrap_or_default().to_string_lossy();

    format!("{target}-{name}")
}

/// Runs one built target, and keeps the inputs that crashed it.
fn fuzz_target(
    target: &str,
    binary: &Path,
    corpus: &Path,
    artifacts: &Path,
    seconds: &str,
    log: Option<&Path>,
) -> Result<(), String> {
    std::fs::create_dir_all(artifacts).map_err(|error| error.to_string())?;
    let mut command = Command::new(binary);
    command
        .arg(corpus)
        .arg(format!("-max_total_time={seconds}"))
        .arg(format!("-artifact_prefix={}/", repo::text(artifacts)))
        .arg("-print_final_stats=1")
        .env("ASAN_OPTIONS", SANITIZER_OPTIONS);

    if let Some(log) = log {
        let file = std::fs::File::create(log).map_err(|error| error.to_string())?;
        let copy = file.try_clone().map_err(|error| error.to_string())?;
        command.stdout(file).stderr(copy);
    }

    let status = command
        .status()
        .map_err(|error| format!("{}: {error}", binary.display()))?;
    let crashes = files::glob(&artifacts.join("*"));
    let kept = repo::path(&["fuzz-crashes"]);

    for crash in &crashes {
        let copy = kept.join(kept_name(target, crash));
        files::copy(crash, &copy)?;
        shrink(binary, crash, &copy);
    }

    match (crashes.len(), status.success()) {
        (0, true) => Ok(()),
        (0, false) => Err(format!("stopped with {status}")),
        (count, _) => Err(format!(
            "crashed on {count} input(s), saved in fuzz-crashes/: {}",
            crashes
                .iter()
                .map(|crash| kept_name(target, crash))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

fn fuzz_all(crate_root: &Path, corpora: &Path, seconds: &str, jobs: usize) -> Result<(), String> {
    let work = repo::scratch()?;
    let binaries = build_targets(crate_root, None)?;
    let waiting = Mutex::new(targets(crate_root));
    let failures = Mutex::new(Vec::new());

    std::thread::scope(|scope| {
        for _ in 0..jobs.max(1) {
            scope.spawn(|| {
                loop {
                    let Some(target) = waiting.lock().ok().and_then(|mut names| names.pop()) else {
                        return;
                    };

                    let corpus = corpora.join(&target);
                    let artifacts = work.0.join(&target);
                    let log = work.0.join(format!("{target}.log"));
                    shrink_corpus(&binaries.join(&target), &corpus);
                    let result = seed_corpus(crate_root, &target, &corpus).and_then(|()| {
                        fuzz_target(
                            &target,
                            &binaries.join(&target),
                            &corpus,
                            &artifacts,
                            seconds,
                            Some(&log),
                        )
                    });

                    match result {
                        Ok(()) => println!("{target}: no crash"),
                        Err(error) => {
                            let output = std::fs::read(&log).unwrap_or_default();
                            println!(
                                "{target}: {error}\n{}",
                                last_lines(&String::from_utf8_lossy(&output))
                            );

                            if let Ok(mut failed) = failures.lock() {
                                failed.push(target);
                            }
                        }
                    }
                }
            });
        }
    });

    let failed = failures.into_inner().unwrap_or_default();

    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("these targets failed: {}", failed.join(", ")))
    }
}

fn last_lines(output: &str) -> String {
    let lines: Vec<&str> = output.lines().collect();

    lines[lines.len().saturating_sub(SHOWN_LINES)..].join("\n")
}

pub fn fuzz(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("fuzz")
        .string("seconds", "60")
        .string("corpus", "")
        .string("target", "rewrite")
        .string("jobs", "1")
        .boolean("all")
        .parse(arguments)?;
    let work = repo::scratch()?;
    let crate_root = repo::path(&["crates", "core", "fuzz"]);

    let corpus = if flags.get("corpus").is_empty() {
        work.0.join("corpus")
    } else {
        std::path::absolute(flags.get("corpus")).map_err(|error| error.to_string())?
    };

    let seconds = flags.get("seconds");

    if flags.flag("all") {
        let jobs = flags
            .get("jobs")
            .parse()
            .map_err(|_| "--jobs takes a number".to_owned())?;
        return fuzz_all(&crate_root, &corpus, &seconds, jobs);
    }

    let target = flags.get("target");
    seed_corpus(&crate_root, &target, &corpus)?;
    let binaries = build_targets(&crate_root, Some(&target))?;

    fuzz_target(
        &target,
        &binaries.join(&target),
        &corpus,
        &work.0.join("artifacts"),
        &seconds,
        None,
    )
    .map_err(|error| format!("{target}: {error}"))
}

pub fn bench(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("bench").parse(arguments)?;
    let mut arguments = strings(&[
        "bench",
        "--quiet",
        "-p",
        "astral-wire",
        "--bench",
        "rewrite",
        "--",
    ]);
    arguments.extend(flags.rest);

    repo::run(&repo::path(&[]), "cargo", &arguments)
}

pub fn replay(arguments: &[String]) -> Result<(), String> {
    let usage = || {
        "usage: astral replay [--out <directory>] <plugin folder>... <capture directory or .bin batches>".to_owned()
    };

    let (mut plugins, mut batches) = (Vec::new(), Vec::new());
    let mut output = None;
    let mut arguments = arguments.iter();

    while let Some(argument) = arguments.next() {
        if argument == "--out" {
            output = arguments.next().map(PathBuf::from);
            continue;
        }

        let path = PathBuf::from(argument);

        if path.is_dir() && path.join("manifest.toml").exists() {
            plugins.push(argument.clone());
        } else if path.is_dir() {
            batches.extend(
                files::glob(&path.join("*.bin"))
                    .iter()
                    .map(|batch| repo::text(batch)),
            );
        } else if argument.ends_with(".bin") {
            batches.push(argument.clone());
        } else if !path.exists() {
            return Err(format!("{argument}: no such file or directory"));
        }
    }

    if plugins.is_empty() || batches.is_empty() {
        return Err(usage());
    }

    batches.sort();

    replay_batches(&plugins, &batches, output.as_deref())
}

const SETTINGS_RECHECK_MS: u64 = 500;

fn plugin_root(plugins: &[String]) -> Result<repo::Scratch, String> {
    let work = repo::scratch()?;
    let root = work.0.join("plugins");
    std::fs::create_dir_all(&root).map_err(|error| error.to_string())?;

    for (index, plugin) in plugins.iter().enumerate() {
        let source = std::fs::canonicalize(plugin).map_err(|error| format!("{plugin}: {error}"))?;
        std::os::unix::fs::symlink(&source, root.join(index.to_string()))
            .map_err(|error| error.to_string())?;
    }

    Ok(work)
}

fn replay_batches(
    plugins: &[String],
    batches: &[String],
    output: Option<&std::path::Path>,
) -> Result<(), String> {
    if let Some(output) = output {
        std::fs::create_dir_all(output).map_err(|error| error.to_string())?;
    }

    use astral_core::lua::host::{self as lua_host, Config};
    let work = plugin_root(plugins)?;
    let settings = repo::text(&work.0.join("settings.toml"));

    let handle = unsafe {
        astral_core::settings::store::astral_settings_open(
            settings.as_ptr().cast(),
            settings.len(),
            SETTINGS_RECHECK_MS,
        )
    };

    if let Some(mut store) = unsafe { astral_core::settings::store::store(handle) } {
        store.set("astral", "developer-mode", serde_json::Value::Bool(true));
        store.save();
    }

    astral_core::app::runtime::install();
    lua_host::start(
        vec![repo::text(&work.0.join("plugins"))],
        handle,
        true,
        Config {
            storage_path: repo::text(&work.0.join("storage.sqlite")),
            ..Config::default()
        },
    );
    astral_core::app::install_decorators();
    let (mut replayed, mut rewritten) = (0usize, 0usize);

    for batch in batches {
        let bytes = std::fs::read(batch).map_err(|error| format!("{batch}: {error}"))?;

        if bytes.is_empty() {
            continue;
        }

        replayed += 1;
        let changed = astral_core::app::rewrite(&bytes);

        if changed.is_some() {
            rewritten += 1;
        }

        if let Some(output) = output {
            let name = PathBuf::from(batch)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            std::fs::write(output.join(&name), &bytes).map_err(|error| error.to_string())?;

            if let Some(changed) = &changed {
                std::fs::write(output.join(format!("{name}.out")), changed)
                    .map_err(|error| error.to_string())?;
            }

            astral_core::app::request_decoration_refresh();
            let refreshed = astral_core::app::pending_updates();

            if !refreshed.is_empty() {
                std::fs::write(output.join(format!("{name}.refresh")), refreshed)
                    .map_err(|error| error.to_string())?;
            }
        }
    }

    let stats = astral_core::wire::decorate::astral_wire_stats();
    println!(
        "replayed {replayed} batches ({rewritten} rewritten): {} authors, {} tagged",
        stats.authors, stats.tagged
    );
    let failures: Vec<String> = lua_host::plugins_json()
        .as_array()
        .into_iter()
        .flatten()
        .filter(|plugin| {
            plugin["failed"].as_bool() == Some(true)
                || !plugin["running"].as_bool().unwrap_or(false)
        })
        .map(|plugin| {
            format!(
                "{}: {}",
                plugin["id"].as_str().unwrap_or_default(),
                plugin["error"].as_str().unwrap_or("not running")
            )
        })
        .collect();
    lua_host::stop();

    for failure in &failures {
        println!("error {failure}");
    }

    if failures.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} plugin(s) failed during the replay",
            failures.len()
        ))
    }
}
