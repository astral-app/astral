use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use astral_core::lua::host as lua_host;
use astral_phone::Simulator;
use astral_phone::addon_test::{AddonTest, Progress};
use serde_json::{Value, json};

use astral_tools_build::flags::Flags;
use astral_tools_build::{files, repo, signing};

const TICK: Duration = Duration::from_millis(5);
const FIRST_SCREEN: &str = "flow";
const ANDROID: &str = "android";

struct Bench {
    simulator: Simulator,
    identifier: String,
}

fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
        * 1000.0
}

fn copy_folder(from: &Path, to: &Path) -> Result<(), String> {
    let mut failure = None;

    files::walk(
        from,
        &|path| path.components().any(|part| part.as_os_str() == "tests"),
        &mut |path| {
            if let Ok(relative) = path.strip_prefix(from)
                && path.is_file()
                && let Err(error) = files::copy(path, &to.join(relative))
            {
                failure = Some(error);
            }
        },
    );

    failure.map_or(Ok(()), Err)
}

fn add_screen(simulator: &mut Simulator, name: &str) -> Result<(), String> {
    let path = repo::path(&["apps", "web", "public", "screens", &format!("{name}.bin")]);

    let Ok(bytes) = std::fs::read(&path) else {
        return Ok(());
    };

    simulator.add_screen(name, &bytes).map(|_| ())
}

impl Bench {
    fn start(folder: &Path, platform: &str, work: &Path) -> Result<Bench, String> {
        let manifest = signing::read_manifest(folder)?;
        copy_folder(folder, &work.join("plugins").join(signing::name_of(folder)))?;
        std::fs::write(
            work.join("settings.toml"),
            "[astral]\ndeveloper-mode = true\n",
        )
        .map_err(|error| format!("Failed to write the bench's settings: {error}"))?;

        let setup = serde_json::from_value(json!({
            "root": repo::text(work),
            "version": "9.0.0",
            "now_ms": now_ms(),
            "scene": "usual",
            "device": { "android": platform == ANDROID },
        }))
        .map_err(|error| format!("Failed to describe the bench's phone: {error}"))?;
        let mut simulator = Simulator::start(setup, |_| Value::Null)?;
        add_screen(&mut simulator, FIRST_SCREEN)?;
        simulator.boot();
        simulator.lift_rate_limits();

        Ok(Bench {
            simulator,
            identifier: manifest.id,
        })
    }

    fn tick(&mut self) -> Result<(), String> {
        std::thread::sleep(TICK);
        let ticked = self.simulator.tick(now_ms());

        for load in ticked
            .effects
            .iter()
            .filter(|effect| effect["kind"] == "load")
        {
            add_screen(
                &mut self.simulator,
                load["name"].as_str().unwrap_or_default(),
            )?;
        }

        Ok(())
    }

    fn run(&mut self, test: &Path) -> Result<(), String> {
        let source = std::fs::read_to_string(test)
            .map_err(|error| format!("Failed to read {}: {error}", test.display()))?;
        let mut test = AddonTest::load(&self.identifier, &test.display().to_string(), &source)?;

        loop {
            match test.advance(&mut self.simulator) {
                Progress::Running { .. } => self.tick()?,
                Progress::Passed => return Ok(()),
                Progress::Failed { message, .. } => return Err(message),
            }
        }
    }
}

/// The tests of `folder` that run against the simulated phone and the real addon system.
pub fn tests_of(folder: &Path) -> Vec<PathBuf> {
    let mut tests: Vec<PathBuf> = std::fs::read_dir(folder.join("tests").join("phone"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "lua"))
        .collect();
    tests.sort();
    tests
}

pub fn run_test(folder: &Path, test: &Path, platform: &str) -> Result<(), String> {
    let work = repo::scratch()?;
    let outcome = Bench::start(folder, platform, &work.0)?.run(test);
    lua_host::stop();

    outcome
}

/// Runs each phone test in a process of its own, because the addon system lives once per process.
pub fn run_folder(folder: &Path, platform: &str) -> Result<usize, String> {
    let tests = tests_of(folder);

    if tests.is_empty() {
        return Ok(0);
    }

    let program = std::env::current_exe()
        .map_err(|error| format!("Failed to find the astral command: {error}"))?;

    for test in &tests {
        let output = std::process::Command::new(&program)
            .arg("phone-test")
            .args([folder, test.as_path()])
            .args(["--platform", platform])
            .output()
            .map_err(|error| format!("Failed to run {}: {error}", test.display()))?;

        if !output.status.success() {
            return Err(format!(
                "{} ({platform}): {}{}",
                test.display(),
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ));
        }
    }

    Ok(tests.len())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("phone-test")
        .string("platform", "ios")
        .parse(arguments)?;

    let [folder, test] = flags.rest.as_slice() else {
        return Err("phone-test needs a plugin folder and a test file".into());
    };

    run_test(Path::new(folder), Path::new(test), &flags.get("platform"))?;
    println!("{test} ok");

    Ok(())
}
