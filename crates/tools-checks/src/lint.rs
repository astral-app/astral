use crate::changes;
use crate::workflows;
use astral_core::lua::compiler;
use astral_tools_build::flags::Flags;
use astral_tools_build::repo::{self, strings};

pub const PLUTO_PATHS: [&str; 4] = [
    "packages/addons/plugins",
    "packages/addons/internal",
    "crates/lua/src",
    "crates/core/tests",
];

pub const KEYWORD_PATHS: [&str; 2] = ["crates/tools/templates", "crates/studio/lua"];

const SHORTER: &str = "--shorter";
const PLUGIN_FOLDER: &str = "packages/addons/";
const TESTS_FOLDER: &str = "/tests/";

pub fn taplo(arguments: &[String]) -> Result<(), String> {
    repo::run_with_env(
        &repo::path(&[]),
        &[("RUST_LOG", "warn")],
        "taplo",
        arguments,
    )
}

pub fn typos(files: &[String]) -> Result<(), String> {
    let mut arguments = strings(&["--format", "brief"]);

    if !files.is_empty() {
        arguments.push("--force-exclude".to_owned());
        arguments.extend(files.iter().cloned());
    }

    repo::run(&repo::path(&[]), "typos", &arguments)
}

pub fn lint_rust() -> Result<(), String> {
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

    if dependencies_changed && !generated_files_follow && repo::has_command("cargo-vet") {
        audited_dependencies(&root)?;
    }

    let scope = match changed.as_deref() {
        Some(files) => changes::affected_packages(files)?,
        None => None,
    };

    clippy(&root, scope.as_deref())
}

/// Dependabot can't refresh the workspace crate or the trust list; `dependabot-merge.yml` does it
/// on main after merging.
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

fn audited_dependencies(root: &std::path::Path) -> Result<(), String> {
    repo::run(root, "cargo", &strings(&["vet", "--locked"]))
        .map_err(|error| format!("cargo-vet found an unaudited dependency; audit it or run cargo vet regenerate exemptions: {error}"))
}

fn clippy(root: &std::path::Path, packages: Option<&[String]>) -> Result<(), String> {
    let mut arguments = strings(&["clippy", "--quiet", "--all-targets"]);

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

    repo::run(root, dev_cargo(), &arguments)
}

pub const FORGE_INSTALL: &str = "curl --proto '=https' --tlsv1.2 -fsSL https://raw.githubusercontent.com/0xtlt/forge/main/install.sh | sh";

/// Local builds and tests go through Forge, a faster codegen backend, when it is installed.
/// `ASTRAL_FORGE=0` falls back to plain Cargo.
pub fn forge_ready() -> bool {
    std::env::var("ASTRAL_FORGE").as_deref() != Ok("0") && repo::has_command("forge")
}

fn dev_cargo() -> &'static str {
    if forge_ready() { "forge" } else { "cargo" }
}

/// Runs each test in its own process with Forge's runner, the local counterpart of nextest.
fn forge_test(root: &std::path::Path, packages: Option<&[String]>) -> Result<(), String> {
    let mut arguments = strings(&["test", "--fast", "--no-fail-fast"]);

    match packages {
        Some(names) => {
            for name in names {
                arguments.extend(strings(&["--package", name]));
            }
        }
        None => arguments.push("--workspace".to_owned()),
    }

    repo::run(root, "forge", &arguments)
}

const NIGHTLY_RUSTFLAGS: &str = "-Zthreads=8 -Zshare-generics=y";
const DEPENDENCIES_ON_LLVM: &str = "profile.dev.package.\"*\".codegen-backend=\"llvm\"";
const TAIL_CALLS_ON_LLVM: &str = "profile.dev.package.astral-pluto-vm.codegen-backend=\"llvm\"";

pub fn cranelift_ready() -> bool {
    std::env::var("ASTRAL_CRANELIFT").as_deref() != Ok("0")
        && repo::toolchain()
            .and_then(|toolchain| {
                repo::output(
                    &repo::path(&[]),
                    "rustup",
                    &strings(&[
                        "component",
                        "list",
                        "--installed",
                        "--toolchain",
                        &toolchain,
                    ]),
                )
            })
            .is_ok_and(|installed| installed.contains("rustc-codegen-cranelift"))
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

fn run_options(arguments: &mut Vec<String>, selected: Option<&str>) {
    arguments.extend(strings(&["--no-fail-fast", "--status-level", "slow"]));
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

    let mut arguments = strings(&[
        "nextest",
        "run",
        "--archive-file",
        archive,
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

pub fn test_rust() -> Result<(), String> {
    let root = repo::path(&[]);
    let archive = test_archive(&astral_tools_build::flags::environment(
        "ASTRAL_TEST_ARCHIVE",
    ));

    if archive.is_none() && test_partition().is_none() && forge_ready() {
        let selected = selected_tests()?;
        let scope = selected.as_ref().map(changes::SelectedTests::packages);

        if scope.as_deref() == Some(&[]) {
            println!("forge test: no Rust crate changed");
            return Ok(());
        }

        if let Some(names) = scope.as_deref() {
            println!("forge test: {}", names.join(", "));
        }

        return forge_test(&root, scope.as_deref());
    }

    require_nextest()?;

    if let Some(TestArchive::Read(path)) = &archive {
        return test_from_archive(&root, path);
    }

    let cranelift = cranelift_ready();
    let target = repo::text(&root.join("target").join("cranelift"));

    let environment: Vec<(&str, &str)> = if cranelift {
        vec![
            ("CARGO_UNSTABLE_CODEGEN_BACKEND", "true"),
            ("CARGO_PROFILE_DEV_CODEGEN_BACKEND", "cranelift"),
            ("CARGO_TARGET_DIR", &target),
            ("RUSTFLAGS", NIGHTLY_RUSTFLAGS),
        ]
    } else {
        Vec::new()
    };

    let mut arguments = Vec::new();

    if cranelift {
        arguments.push(format!("+{}", repo::toolchain()?));
    }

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
        arguments.push("--timings".to_owned());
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

    if cranelift {
        for config in [DEPENDENCIES_ON_LLVM, TAIL_CALLS_ON_LLVM] {
            arguments.extend(["--config".to_owned(), config.to_owned()]);
        }
    }

    match (&archive, filterset) {
        (Some(TestArchive::Write(path)), Some(filter)) => store_filter(path, filter)?,
        (Some(_), _) => {}
        (None, _) => run_options(&mut arguments, filterset),
    }

    repo::run_with_env(&root, &environment, "cargo", &arguments)?;

    if timed {
        let target = if cranelift {
            root.join("target").join("cranelift")
        } else {
            root.join("target")
        };

        crate::build_budget::check(&root, &target)?;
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

pub fn typecheck_lua() -> Result<(), String> {
    let files: Vec<String> = pluto_files()?
        .into_iter()
        .filter(|file| file.starts_with("packages/addons/") && !file.contains("/tests/"))
        .collect();

    crate::lsp::check_errors(&files)
}

pub const PARTS: [&str; 4] = ["rust", "lua", "native", "web"];

pub fn wanted_parts(only: &str) -> Result<Vec<&'static str>, String> {
    if only.is_empty() {
        return Ok(PARTS.to_vec());
    }

    let parts: Vec<&'static str> = PARTS
        .iter()
        .copied()
        .filter(|part| only.split(',').any(|wanted| wanted == *part))
        .collect();

    if parts.len() != only.split(',').count() {
        return Err(format!("--only takes {}", PARTS.join(", ")));
    }

    Ok(parts)
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("lint").string("only", "").parse(arguments)?;
    let parts = wanted_parts(&flags.get("only"))?;

    if parts.contains(&"lua") {
        lint_lua()?;
    }

    if parts.contains(&"rust") {
        crate::objc_calls::check_all()?;
        lint_rust()?;
        crate::rust_magic::check_all()?;
        crate::rust_exports::check_all()?;
        crate::unit_tests::check_all()?;
    }

    if parts.contains(&"web") {
        crate::web_lint::lint_web()?;
    }

    Ok(())
}

pub fn keyword_files() -> Result<Vec<String>, String> {
    let mut files = pluto_files()?;

    for directory in KEYWORD_PATHS {
        collect_lua(&repo::path(&[directory]), &mut files)?;
    }

    files.sort();
    Ok(files)
}

pub fn pluto_files() -> Result<Vec<String>, String> {
    let mut files = Vec::new();

    for directory in PLUTO_PATHS {
        collect_lua(&repo::path(&[directory]), &mut files)?;
    }

    files.sort();
    Ok(files)
}

fn collect_lua(directory: &std::path::Path, files: &mut Vec<String>) -> Result<(), String> {
    let entries = std::fs::read_dir(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?;

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            collect_lua(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "lua") {
            files.push(repo::text(&path));
        }
    }

    Ok(())
}

/// The folder with the manifest of the addon that a file belongs to.
fn addon_folder(file: &str) -> Option<std::path::PathBuf> {
    repo::path(&[file])
        .ancestors()
        .skip(1)
        .find(|folder| folder.join("manifest.toml").is_file())
        .map(std::path::Path::to_owned)
}

fn impossible_values(source: &[u8], file: &str) -> Vec<String> {
    astral_lint::impossible::findings(&String::from_utf8_lossy(source))
        .into_iter()
        .map(|finding| format!("{file}:{}: {}", finding.line, finding.message))
        .collect()
}

fn compile_problems(source: &[u8], file: &str) -> Vec<String> {
    let is_addon_code = file.contains(PLUGIN_FOLDER) && !file.contains(TESTS_FOLDER);
    let globals = is_addon_code.then(compiler::addon_globals);

    match compiler::warnings(source, &format!("@{file}"), globals) {
        Ok(warnings) => impossible_values(source, file)
            .into_iter()
            .chain(warnings.iter().map(|warning| {
                format!(
                    "{file}:{}: {} [{}]",
                    warning.line,
                    warning.message,
                    warning.kind.name()
                )
            }))
            .collect(),
        Err(error) => vec![error.to_string()],
    }
}

pub fn check_pluto(files: &[String]) -> Result<(), String> {
    let mut problems = std::collections::BTreeSet::new();

    for file in files {
        let path = repo::path(&[file]);
        let text = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let check = || compile_problems(&text, file);

        problems.extend(match addon_folder(file) {
            Some(folder) => compiler::from_folder(&folder, check),
            None => check(),
        });
    }

    if problems.is_empty() {
        return Ok(());
    }

    let report: Vec<String> = problems.into_iter().collect();
    Err(format!("pluto:\n{}", report.join("\n")))
}

fn lint_lua() -> Result<(), String> {
    crate::lua_format::check(&crate::lua_format::sdk_files()?)?;
    taplo(&strings(&["lint"]))?;
    taplo(&strings(&["format", "--check"]))?;
    typos(&[])?;
    crate::toml_tables::check(&crate::toml_tables::tracked_files()?)?;
    crate::json_files::check(&crate::json_files::tracked_files()?)?;
    check_pluto(&pluto_files()?)?;
    crate::lua_keywords::check(&keyword_files()?)?;
    typecheck_lua()?;
    crate::lua_enums::check_plugins()?;
    crate::api_examples::check()?;
    crate::api_floor::check_plugins()?;
    crate::lua_permissions::check_plugins()?;
    crate::setting_keys::check_plugins()?;
    crate::lua_icons::check_plugins()?;
    crate::lua_strings::check_plugins()?;
    crate::lua_modern::check_plugins()?;
    crate::lua_hot_paths::check_plugins()?;
    crate::examples::check_docs()?;
    crate::old_paths::check()?;
    crate::addon_manifests::check()?;
    crate::lua_enums::sync_sdk(true)?;
    crate::phoenix_props::run(true)?;
    crate::sdk_wit::run(true)?;
    crate::introduced::run(true)?;
    workflows::lint_all()
}

pub fn format(paths: &[String]) -> Result<(), String> {
    if let Some((_, paths)) = paths.split_first().filter(|(flag, _)| *flag == SHORTER) {
        return crate::lua_format::shorten(paths);
    }

    if !paths.is_empty() {
        return crate::lua_format::lay_out(paths);
    }

    astral_tools_build::toml_json::write_all()?;
    crate::lua_format::fix(&crate::lua_format::sdk_files()?)?;
    crate::toml_tables::fix(&crate::toml_tables::tracked_files()?)?;
    taplo(&strings(&["format"]))?;
    crate::lua_keywords::fix_files(&keyword_files()?)?;
    repo::run(&repo::path(&[]), "cargo", &strings(&["fmt", "--all"]))?;
    crate::web_lint::format_web()?;
    workflows::format_all()
}
