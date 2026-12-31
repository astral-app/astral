use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use astral_core::lua::api::{HostFunction, Mode, Outcome};
use astral_core::lua::handle::{Lua, OwnedLua};
use astral_core::lua::host::{graphemes, markdown, test_globals};
use astral_core::lua::libraries;
use astral_core::lua::sandbox::PLUTO_LIBRARIES;

use astral_tools_build::repo;

use astral_tools_build::signing;

const HARNESS: &str = include_str!("../../tools/support/standalone-harness.lua");
const PRELUDE: &str = include_str!("../../lua/src/prelude.lua");
const PROPERTY: &str = include_str!("../../tools/support/property.lua");
const UTILITIES: &str = include_str!("../../tools/support/test-utilities.lua");
const SECONDS_PER_DAY: i64 = 86_400;

thread_local! {
    static STARTED: Instant = Instant::now();
}

fn read_file(lua: &mut Lua) -> Outcome {
    let path = lua.text(1).unwrap_or_default();

    match std::fs::read(&path) {
        Ok(bytes) => {
            lua.push_bytes(&bytes);

            Ok(1)
        }
        Err(error) => {
            lua.push_nil();
            lua.push_str(&format!("{path}: {error}"));

            Ok(2)
        }
    }
}

fn unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        })
}

fn time(lua: &mut Lua) -> Outcome {
    lua.push_integer(unix_seconds());

    Ok(1)
}

fn clock(lua: &mut Lua) -> Outcome {
    lua.push_number(STARTED.with(Instant::elapsed).as_secs_f64());

    Ok(1)
}

fn civil(seconds: i64) -> [i64; 6] {
    let days = seconds.div_euclid(SECONDS_PER_DAY);
    let of_day = seconds.rem_euclid(SECONDS_PER_DAY);
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;

    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };

    let year = year_of_era + era * 400 + i64::from(month <= 2);
    [
        year,
        month,
        day,
        of_day / 3600,
        of_day % 3600 / 60,
        of_day % 60,
    ]
}

pub fn format_utc(format: &str, seconds: i64) -> Result<String, String> {
    let [year, month, day, hour, minute, second] = civil(seconds);
    let mut out = String::new();
    let mut characters = format.trim_start_matches('!').chars();

    while let Some(character) = characters.next() {
        if character != '%' {
            out.push(character);
            continue;
        }

        match characters.next() {
            Some('Y') => out.push_str(&year.to_string()),
            Some('m') => out.push_str(&format!("{month:02}")),
            Some('d') => out.push_str(&format!("{day:02}")),
            Some('H') => out.push_str(&format!("{hour:02}")),
            Some('M') => out.push_str(&format!("{minute:02}")),
            Some('S') => out.push_str(&format!("{second:02}")),
            Some('%') => out.push('%'),
            other => {
                return Err(format!(
                    "os.date: astral-dev tests do not support %{}",
                    other.unwrap_or(' ')
                ));
            }
        }
    }

    Ok(out)
}

fn date(lua: &mut Lua) -> Outcome {
    let format = lua
        .text(1)
        .unwrap_or_else(|| "%Y-%m-%d %H:%M:%S".to_owned());

    let seconds = if lua.is_none_or_nil(2) {
        unix_seconds()
    } else {
        lua.to_integer(2)
    };

    lua.push_str(&format_utc(&format, seconds)?);

    Ok(1)
}

pub fn open_libraries(lua: &mut Lua) {
    lua.open_libraries(&libraries::STANDARD);
    lua.open_libraries(&PLUTO_LIBRARIES);
    test_globals::install(lua);
}

fn push_native(lua: &mut Lua) {
    let functions: [(&str, HostFunction); 11] = [
        ("read", read_file),
        ("desugar", test_globals::desugar),
        ("with_values", test_globals::with_values),
        ("time", time),
        ("clock", clock),
        ("date", date),
        ("graphemes", graphemes::graphemes),
        ("isolate", graphemes::isolate),
        ("length", graphemes::length),
        ("markdown", markdown::markdown),
        ("truncate", graphemes::truncate),
    ];
    lua.new_table();

    for (name, function) in functions {
        lua.push_function(function);
        lua.set_field(-2, name);
    }
}

pub fn run_test(folder: &Path, test: &Path, main: &Path, platform: &str) -> Result<(), String> {
    run_harness(folder, test, main, platform, None)
        .map(|_| ())
        .map_err(|(error, _)| error)
}

/// Runs a test, and gives the text a global has when it ends, also after an error.
pub fn run_harness(
    folder: &Path,
    test: &Path,
    main: &Path,
    platform: &str,
    result_global: Option<&str>,
) -> Result<Option<String>, (String, Option<String>)> {
    let result = |lua: &mut Lua| {
        let name = result_global?;
        lua.get_global(name);

        lua.text(-1)
    };

    let mut lua = OwnedLua::new();
    open_libraries(&mut lua);
    let arguments = [
        crate::lua_enums::lua_table(),
        repo::text(folder),
        repo::text(test),
        repo::text(main),
        PRELUDE.to_owned(),
        PROPERTY.to_owned(),
        platform.to_owned(),
        UTILITIES.to_owned(),
    ];

    if lua.load(HARNESS.as_bytes(), "=harness", Mode::Text) {
        push_native(&mut lua);

        for argument in &arguments {
            lua.push_str(argument);
        }

        if astral_core::lua::compiler::from_folder(folder, || lua.pcall(9, 0)) {
            return Ok(result(&mut lua));
        }
    }

    let error = lua.text(-1).unwrap_or_else(|| "unknown error".to_owned());

    Err((error, result(&mut lua)))
}

pub fn tests_of(folder: &Path) -> Vec<PathBuf> {
    let mut tests: Vec<PathBuf> = std::fs::read_dir(folder.join("tests"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "lua"))
        .collect();
    tests.sort();
    tests
}

fn test_platforms(main: &Path) -> Vec<&'static str> {
    let source = std::fs::read(main).unwrap_or_default();

    if astral_core::lua::platform_constants::uses_constants(&source) {
        astral_core::lua::platform_constants::PLATFORMS.to_vec()
    } else {
        vec![astral_core::lua::platform_constants::current()]
    }
}

const REPLAY_DRIVER: &str = include_str!("../../tools/support/replay-driver.lua");
const UPDATE_REPLAYS: &str = "ASTRAL_UPDATE_REPLAYS";

fn lua_literal(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Null => "nil".into(),
        serde_json::Value::Bool(flag) => flag.to_string(),
        serde_json::Value::Number(number) => number.to_string(),
        serde_json::Value::String(text) => format!("{text:?}"),
        serde_json::Value::Array(items) => format!(
            "{{{}}}",
            items.iter().map(lua_literal).collect::<Vec<_>>().join(", ")
        ),
        serde_json::Value::Object(fields) => format!(
            "{{{}}}",
            fields
                .iter()
                .map(|(key, value)| format!("[{key:?}] = {}", lua_literal(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

pub fn replay_cases(folder: &Path) -> Vec<PathBuf> {
    let mut cases: Vec<PathBuf> = std::fs::read_dir(folder.join("tests").join("replay"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "toml")
        })
        .collect();
    cases.sort();
    cases
}

pub fn replay(folder: &Path, case: &Path, main: &Path, platform: &str) -> Result<String, String> {
    let text = std::fs::read_to_string(case)
        .map_err(|error| format!("Failed to read {}: {error}", case.display()))?;
    let parsed: toml::Table =
        toml::from_str(&text).map_err(|error| format!("{}: {error}", case.display()))?;
    let events = serde_json::to_value(
        parsed
            .get("event")
            .cloned()
            .unwrap_or(toml::Value::Array(Vec::new())),
    )
    .map_err(|error| error.to_string())?;
    let name = case.file_stem().unwrap_or_default().to_string_lossy();

    replay_events(folder, &events, main, platform, &name)
}

pub fn load_replay(folder: &Path, main: &Path, platform: &str) -> Result<(), String> {
    let traced = replay_events(folder, &serde_json::json!([]), main, platform, "load")?;
    let errors: Vec<&str> = traced
        .lines()
        .filter(|line| line.starts_with("error: "))
        .collect();

    if errors.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "loading under the replay recorder failed: {}",
            errors.join("; ")
        ))
    }
}

fn replay_events(
    folder: &Path,
    events: &serde_json::Value,
    main: &Path,
    platform: &str,
    name: &str,
) -> Result<String, String> {
    let driver = std::env::temp_dir().join(format!(
        "astral-replay-{}-{}-{name}.lua",
        std::process::id(),
        folder.file_name().unwrap_or_default().to_string_lossy()
    ));
    std::fs::write(
        &driver,
        format!("EVENTS = {}\n{REPLAY_DRIVER}", lua_literal(events)),
    )
    .map_err(|error| format!("Failed to write the replay driver: {error}"))?;
    let traced = run_harness(folder, &driver, main, platform, Some("ASTRAL_REPLAY_TRACE"));
    let _ = std::fs::remove_file(&driver);

    traced
        .map_err(|(error, _)| error)?
        .ok_or_else(|| "the replay left no trace".into())
}

fn check_replay(folder: &Path, case: &Path, main: &Path, platform: &str) -> Result<(), String> {
    let actual = replay(folder, case, main, platform)?;
    let expected_path = case.with_extension("expected");

    if std::env::var_os(UPDATE_REPLAYS).is_some() {
        return std::fs::write(&expected_path, &actual)
            .map_err(|error| format!("Failed to write {}: {error}", expected_path.display()));
    }

    let expected = std::fs::read_to_string(&expected_path).map_err(|_| {
        format!(
            "{} has no snapshot; run with {UPDATE_REPLAYS}=1 to record it",
            case.display()
        )
    })?;

    if actual == expected {
        return Ok(());
    }

    let line = actual
        .lines()
        .zip(expected.lines())
        .position(|(left, right)| left != right)
        .unwrap_or_else(|| actual.lines().count().min(expected.lines().count()));

    Err(format!(
        "{} differs from its snapshot at line {}:\n  now:      {}\n  recorded: {}",
        case.display(),
        line + 1,
        actual.lines().nth(line).unwrap_or("<end>"),
        expected.lines().nth(line).unwrap_or("<end>")
    ))
}

pub fn run_folder(folder: &Path) -> Result<usize, String> {
    let manifest = signing::read_manifest(folder)?;
    let main = folder.join(&manifest.main);
    let tests = tests_of(folder);
    let mut phone_tests = 0;

    for platform in test_platforms(&main) {
        for test in &tests {
            let name = test
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            run_test(folder, test, &main, platform)
                .map_err(|error| format!("{}/{name} ({platform}): {error}", manifest.id))?;
        }

        phone_tests = crate::phone_bench::run_folder(folder, platform)?;
    }

    let examples = crate::examples::run_folder(folder, &main)
        .map_err(|error| format!("{}: {error}", manifest.id))?;
    let cases = replay_cases(folder);

    for case in &cases {
        check_replay(
            folder,
            case,
            &main,
            astral_core::lua::platform_constants::current(),
        )
        .map_err(|error| format!("{}: {error}", manifest.id))?;
    }

    Ok(tests.len() + phone_tests + cases.len() + examples)
}
