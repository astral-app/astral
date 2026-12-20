use std::path::Path;

use crate::lint;
use astral_tools_build::flags::{Flags, environment};
use astral_tools_build::repo::{self, strings};
use astral_tools_build::signing;

fn pluto_runner_sources() -> Result<Vec<std::path::PathBuf>, String> {
    let mut sources = Vec::new();

    for directory in [
        repo::path(&["vendor", "pluto", "src"]),
        repo::path(&["vendor", "pluto", "src", "vendor", "Soup", "soup"]),
    ] {
        let entries = std::fs::read_dir(&directory)
            .map_err(|error| format!("{}: {error}", directory.display()))?;

        for entry in entries.flatten() {
            let path = entry.path();
            let compiled = path.extension().is_some_and(|extension| extension == "cpp");
            let stem = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();

            if !compiled || stem == "luac" {
                continue;
            }

            sources.push(path);
        }
    }

    sources.sort();
    Ok(sources)
}

fn compile_runner_object(source: &Path, object: &Path, optimization: &str) -> Result<(), String> {
    let status = std::process::Command::new("c++")
        .args(["-std=c++20", optimization, "-w", "-DLUA_USE_POSIX", "-c"])
        .arg(source)
        .arg("-o")
        .arg(object)
        .status()
        .map_err(|error| format!("c++ for {}: {error}", source.display()))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("could not compile {}", source.display()))
    }
}

pub fn build_lua() -> Result<String, String> {
    build_pluto("-O1")
}

pub fn build_pluto(optimization: &str) -> Result<String, String> {
    let pluto = repo::path(&["vendor", "pluto"]);
    let revision = repo::output(
        &pluto,
        "git",
        &strings(&["rev-parse", "--short=12", "HEAD"]),
    )?;
    let directory = repo::path(&["target", "pluto-runner"]);
    let level = optimization.trim_start_matches('-');
    let binary = directory.join(format!("pluto-{}-{level}", revision.trim()));

    if binary.exists() {
        return Ok(repo::text(&binary));
    }

    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    let sources = pluto_runner_sources()?;
    let objects: Vec<std::path::PathBuf> = (0..sources.len())
        .map(|index| directory.join(format!("runner-{level}-{index}.o")))
        .collect();
    let workers = std::thread::available_parallelism().map_or(4, usize::from);
    let pairs: Vec<_> = sources.iter().zip(&objects).collect();
    let failures: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = pairs
            .chunks(pairs.len().div_ceil(workers))
            .map(|chunk| {
                scope.spawn(move || {
                    chunk
                        .iter()
                        .filter_map(|(source, object)| {
                            compile_runner_object(source, object, optimization).err()
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().unwrap_or_default())
            .collect()
    });

    if let Some(failure) = failures.first() {
        return Err(failure.clone());
    }

    let mut arguments: Vec<String> = objects.iter().map(|object| repo::text(object)).collect();
    arguments.extend(strings(&["-o", &repo::text(&binary), "-lm", "-lresolv"]));

    if cfg!(target_os = "linux") {
        arguments.extend(strings(&["-ldl", "-lpthread"]));
    } else {
        arguments.push("-lreadline".into());
    }

    repo::run(&repo::path(&[]), "c++", &arguments)?;
    Ok(repo::text(&binary))
}

fn enum_arguments(work: &Path, mirror: &crate::desugared::Mirror) -> Result<[String; 2], String> {
    let path = work.join("enums.lua");
    std::fs::write(&path, format!("return {}\n", crate::lua_enums::lua_table()))
        .map_err(|error| format!("Failed to write {}: {error}", path.display()))?;
    let preamble = repo::path(&["crates", "tools", "support", "enum-preamble.lua"]);

    Ok([mirror.file(&preamble)?, repo::text(&path)])
}

fn mirrored(mirror: &crate::desugared::Mirror, path: &Path) -> Result<String, String> {
    Ok(repo::text(&mirror.root().join(mirror.file(path)?)))
}

fn run_plugin_folder(
    folder: &Path,
    work: &Path,
    mirror: &crate::desugared::Mirror,
    shared: &[String; 3],
) -> Result<(), String> {
    let [preamble, enums, prelude] = shared;
    let manifest = signing::read_manifest(folder)?;
    let main = folder.join(&manifest.main);
    let source = std::fs::read(&main).unwrap_or_default();

    let platforms: &[&str] = if astral_core::lua::platform_constants::uses_constants(&source) {
        &astral_core::lua::platform_constants::PLATFORMS
    } else {
        &["ios"]
    };

    let main = mirrored(mirror, &main)?;
    let tests = crate::plugin_tests::tests_of(folder)
        .iter()
        .map(|test| mirrored(mirror, test))
        .collect::<Result<Vec<_>, _>>()?;
    let snapshots = work.join(format!("{}-snapshots.jsonl", signing::name_of(folder)));
    let _ = std::fs::remove_file(&snapshots);
    let snapshot_file = repo::text(&snapshots);

    for platform in platforms {
        for test in &tests {
            crate::vm_runner::run(
                &[
                    preamble.clone(),
                    enums.clone(),
                    test.clone(),
                    main.clone(),
                    prelude.clone(),
                    (*platform).to_owned(),
                ],
                &[(crate::ui_snapshots::FILE_VARIABLE, snapshot_file.as_str())],
            )
            .map_err(|error| format!("{}: {error}", signing::name_of(folder)))?;
        }
    }

    crate::ui_snapshots::check(folder, &snapshots)
}

fn run_plugin_folders(
    folders: &[std::path::PathBuf],
    work: &Path,
    mirror: &crate::desugared::Mirror,
    shared: &[String; 3],
) -> Vec<String> {
    let workers = std::thread::available_parallelism().map_or(4, usize::from);
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut failures = Vec::new();
                    loop {
                        let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(folder) = folders.get(index) else {
                            return failures;
                        };
                        if let Err(failure) = run_plugin_folder(folder, work, mirror, shared) {
                            failures.push(failure);
                        }
                    }
                })
            })
            .collect();
        let mut failures: Vec<String> = handles
            .into_iter()
            .flat_map(|handle| handle.join().unwrap_or_default())
            .collect();
        failures.sort();
        failures
    })
}

pub fn test_lua(work: &Path) -> Result<(), String> {
    let mirror = crate::desugared::Mirror::new(work)?;
    mirror.tree(&repo::path(&["crates", "tools", "support"]))?;
    let [preamble, enums] = enum_arguments(work, &mirror)?;
    let preamble = repo::text(&mirror.root().join(preamble));
    let prelude = mirrored(
        &mirror,
        &repo::path(&["crates", "lua", "src", "prelude.lua"]),
    )?;
    crate::vm_runner::run(
        &[
            preamble.clone(),
            enums.clone(),
            mirrored(
                &mirror,
                &repo::path(&["crates", "core", "tests", "prelude-test.lua"]),
            )?,
            prelude.clone(),
        ],
        &[],
    )
    .map_err(|error| format!("prelude: {error}"))?;

    let selected = selected_plugin_folders()?;
    let mut folders = Vec::new();

    for folder in repo::all_plugin_folders()? {
        if !selected
            .as_ref()
            .is_none_or(|names| names.contains(&signing::name_of(&folder)))
        {
            continue;
        }
        mirror.tree(&folder)?;
        folders.push(folder);
    }

    let failures = run_plugin_folders(&folders, work, &mirror, &[preamble, enums, prelude]);

    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

fn plugin_dependencies() -> Result<std::collections::BTreeMap<String, (String, Vec<String>)>, String>
{
    let mut plugins = std::collections::BTreeMap::new();

    for folder in repo::all_plugin_folders()? {
        let text = repo::read(&folder.join("manifest.toml"))?;
        let manifest: toml::Table =
            toml::from_str(&text).map_err(|error| format!("{}: {error}", folder.display()))?;
        let id = manifest
            .get("id")
            .and_then(toml::Value::as_str)
            .unwrap_or_default();
        let depends = manifest
            .get("depends")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.as_str().or_else(|| entry.get("id")?.as_str()))
            .map(str::to_owned)
            .collect();
        plugins.insert(signing::name_of(&folder), (id.to_owned(), depends));
    }

    Ok(plugins)
}

fn selected_plugin_folders() -> Result<Option<std::collections::BTreeSet<String>>, String> {
    let Some(changed) =
        crate::changes::changed_plugin_folders(crate::changes::changed_files().as_deref())
    else {
        return Ok(None);
    };
    let selected = crate::changes::with_plugin_dependents(changed, &plugin_dependencies()?);
    println!(
        "lua: testing {} changed plugin(s) and their dependents",
        selected.len()
    );

    Ok(Some(selected))
}

pub fn test_signatures() -> Result<(), String> {
    let key = signing::public_key()?;
    let folders = repo::plugin_folders()?;

    for folder in &folders {
        signing::verify_plugin(folder, &key)?;
        signing::verify_bytecode(folder)?;
    }

    for folder in repo::internal_plugin_folders()? {
        signing::verify_bytecode(&folder)?;
    }

    for folder in repo::pack_folders()? {
        signing::verify_pack(&folder, &key)?;
    }

    signing::verify_catalog(&key)
}

fn test_locator(phoenix: &str) -> Result<(), String> {
    let image = std::fs::read(phoenix).map_err(|error| format!("{phoenix}: {error}"))?;

    astral_tools_build::wire_probe::test_locator(&image)
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("test")
        .string("phoenix", &environment("ASTRAL_PHOENIX_BINARY"))
        .string("only", "")
        .boolean("skip-signatures")
        .parse(arguments)?;
    let parts = lint::wanted_parts(&flags.get("only"))?;
    let work = repo::scratch()?;

    if parts.contains(&"rust") {
        lint::test_rust()?;
    }

    if parts.contains(&"native") {
        let phoenix = flags.get("phoenix");

        if !phoenix.is_empty() {
            test_locator(&phoenix)?;
        }
    }

    if parts.contains(&"lua") {
        test_lua(&work.0)?;
        let running = crate::stand_in::run_stand_in(&work.0.join("stand-in"), "")?;
        println!("stand-in Phoenix: {running} plugins ran without errors");
        if !flags.flag("skip-signatures") {
            test_signatures()?;
        }

        astral_tools_build::readme::test()?;
        astral_tools_build::catalog::test()?;
    }

    Ok(())
}
