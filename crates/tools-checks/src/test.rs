use std::path::Path;

use crate::lint;
use astral_start::rust;
use astral_tools_build::flags::{Flags, environment};
use astral_tools_build::repo;
use astral_tools_build::signing;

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

        crate::phone_bench::run_folder(folder, platform)?;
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

/// Tests the changed plugins and those that depend on them.
pub fn test_changed_lua(work: &Path) -> Result<(), String> {
    test_lua(work, selected_plugin_folders()?.as_ref())
}

fn test_lua(
    work: &Path,
    selected: Option<&std::collections::BTreeSet<String>>,
) -> Result<(), String> {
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

    let mut folders = Vec::new();

    for folder in repo::all_plugin_folders()? {
        if !selected.is_none_or(|names| names.contains(&signing::name_of(&folder))) {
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

fn test_locator(phoenix: &str) -> Result<(), String> {
    let image = std::fs::read(phoenix).map_err(|error| format!("{phoenix}: {error}"))?;

    astral_tools_build::wire_probe::test_locator(&image)
}

fn test_web() -> Result<(), String> {
    let site = repo::path(&["apps", "web"]);

    if !site.join("node_modules").exists() {
        repo::run(
            &site,
            "bun",
            &["install", "--frozen-lockfile"].map(str::to_owned),
        )?;
    }

    repo::run(&site, "bun", &["run", "test"].map(str::to_owned))
}

/// The names of the plugin folders somebody asked to test.
fn asked_folders(asked: &[String]) -> Result<std::collections::BTreeSet<String>, String> {
    let known = repo::all_plugin_folders()?;

    asked
        .iter()
        .map(|folder| {
            let name = signing::name_of(Path::new(folder));

            known
                .iter()
                .any(|known| signing::name_of(known) == name)
                .then_some(name)
                .ok_or_else(|| format!("{folder} is not the folder of a plugin"))
        })
        .collect()
}

fn test_folders(asked: &[String]) -> Result<(), String> {
    let folders = asked_folders(asked)?;
    let work = repo::scratch()?;
    test_lua(&work.0, Some(&folders))?;

    let shipped: Vec<String> = repo::plugin_folders()?
        .iter()
        .map(|folder| signing::name_of(folder))
        .filter(|name| folders.contains(name))
        .collect();

    if !shipped.is_empty() {
        crate::stand_in::run_stand_in(&work.0.join("stand-in"), &shipped)?;
    }

    println!("{} plugin(s) passed their tests", folders.len());

    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("test")
        .string("phoenix", &environment("ASTRAL_PHOENIX_BINARY"))
        .string("only", "")
        .boolean("skip-signatures")
        .boolean("remote")
        .parse(arguments)?;

    if !flags.rest.is_empty() {
        return test_folders(&flags.rest);
    }

    if flags.flag("remote") {
        return match flags.get("only").as_str() {
            "" | "rust" => crate::remote::test(),
            _ => Err("--remote runs the Rust tests only".to_owned()),
        };
    }

    let parts = lint::wanted_parts(&flags.get("only"))?;
    let work = repo::scratch()?;

    if parts.contains(&"rust") {
        rust::test()?;
    }

    if parts.contains(&"native") {
        let phoenix = flags.get("phoenix");

        if !phoenix.is_empty() {
            test_locator(&phoenix)?;
        }
    }

    if parts.contains(&"lua") {
        test_changed_lua(&work.0)?;
        let running = crate::stand_in::run_stand_in(&work.0.join("stand-in"), &[])?;
        println!("stand-in Phoenix: {running} plugins ran without errors");

        if !flags.flag("skip-signatures") {
            signing::verify_all()?;
        }

        astral_tools_build::readme::test()?;
        astral_tools_build::catalog::test()?;
    }

    if parts.contains(&"web") {
        test_web()?;
    }

    Ok(())
}
