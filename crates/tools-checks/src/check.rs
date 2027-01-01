use std::path::Path;

use crate::changes;
use crate::lint;
use crate::test;
use crate::workflows;
use astral_start::rust;
use astral_tools_build::flags::Flags;
use astral_tools_build::repo::{self, strings, under};

type Affects = fn(&str) -> bool;
type Step = fn(&[String], &Path) -> Result<(), String>;

pub struct Rule {
    pub name: &'static str,
    pub affects: Affects,
    pub run: Step,
    file_scoped: bool,
    text_only: bool,
}

impl Rule {
    fn files(name: &'static str, affects: Affects, run: Step) -> Rule {
        Rule {
            name,
            affects,
            run,
            file_scoped: true,
            text_only: false,
        }
    }

    fn text(name: &'static str, affects: Affects, run: Step) -> Rule {
        Rule {
            text_only: true,
            ..Rule::files(name, affects, run)
        }
    }

    fn whole(name: &'static str, affects: Affects, run: Step) -> Rule {
        Rule {
            name,
            affects,
            run,
            file_scoped: false,
            text_only: false,
        }
    }

    pub fn is_text_only(&self) -> bool {
        self.text_only
    }
}

const NATIVE: [&str; 5] = ["c", "h", "m", "mm", "cpp"];
const ADDON_LUA: [&str; 2] = ["packages/addons/plugins/", "packages/addons/internal/"];
const CORE_LUA: [&str; 2] = ["crates/lua/", "crates/core/tests/"];

fn native(path: &str) -> bool {
    NATIVE.contains(&repo::extension(path))
}

fn rust(path: &str) -> bool {
    path == "Cargo.toml"
        || path == "Cargo.lock"
        || under(
            path,
            &[
                "crates/base/",
                "crates/core/",
                "crates/devices/",
                "crates/diagnostics/",
                "crates/discord/",
                "crates/graphics/",
                "crates/lua/",
                "crates/tools/",
                "crates/tools-build/",
                "crates/tools-checks/",
                "crates/wire/",
                "apps/android/native/",
                "apps/ios/",
            ],
        ) && (repo::extension(path) == "rs"
            || path.ends_with("/Cargo.toml")
            || path.ends_with("/Cargo.lock"))
}

fn rust_source(path: &str) -> bool {
    repo::extension(path) == "rs"
        && under(
            path,
            &[
                "crates/base/",
                "crates/core/",
                "crates/devices/",
                "crates/diagnostics/",
                "crates/discord/",
                "crates/graphics/",
                "crates/lua/",
                "crates/tools/",
                "crates/tools-build/",
                "crates/tools-checks/",
                "crates/wire/",
            ],
        )
        && !path.contains("/tests/")
}

fn rust_file(path: &str) -> bool {
    repo::extension(path) == "rs" && under(path, &["crates/", "apps/", "packages/"])
}

fn lua(path: &str) -> bool {
    repo::extension(path) == "lua" && under(path, &["crates/", "apps/", "packages/"])
}

fn addon_lua(path: &str) -> bool {
    lua(path) && under(path, &ADDON_LUA)
}

fn pluto_lua(path: &str) -> bool {
    addon_lua(path) || lua(path) && under(path, &CORE_LUA)
}

fn plugin_code(path: &str) -> bool {
    lua(path) && under(path, &["packages/addons/plugins/"]) && !path.contains("/tests/")
}

type Fix = fn(&[String]) -> Result<(), String>;

pub struct Fixer {
    pub name: &'static str,
    pub affects: Affects,
    pub fix: Fix,
}

pub fn fixers() -> Vec<Fixer> {
    vec![
        Fixer {
            name: "fn keyword",
            affects: |path| {
                lua(path) && (under(path, &["packages/addons/"]) || under(path, &CORE_LUA))
            },
            fix: crate::lua_keywords::fix_files,
        },
        Fixer {
            name: "enum members for string literals",
            affects: addon_lua,
            fix: crate::lua_enums::fix_files,
        },
        Fixer {
            name: "min_api_version for the APIs used",
            affects: plugin_code,
            fix: crate::api_floor::fix_files,
        },
        Fixer {
            name: "rust padding lines",
            affects: rust_file,
            fix: crate::rust_padding::fix_files,
        },
    ]
}

fn apply_fixes(changed: &[String]) -> Result<(), String> {
    for fixer in fixers() {
        let files: Vec<String> = changed
            .iter()
            .filter(|path| (fixer.affects)(path) && repo::exists(path))
            .cloned()
            .collect();

        if !files.is_empty() {
            println!("check --fix: {}", fixer.name);
            (fixer.fix)(&files)?;
        }
    }

    Ok(())
}

pub fn rules() -> Vec<Rule> {
    vec![
        Rule::text(
            "objc boolean boxing",
            |path| matches!(repo::extension(path), "m" | "mm") && under(path, &["apps/"]),
            |files, _| crate::objc_boxing::check(files),
        ),
        Rule::text(
            "objective-c calls",
            |path| repo::extension(path) == "rs" && under(path, &["apps/ios/src/"]),
            |files, _| crate::objc_calls::check(files),
        ),
        Rule::whole("rust", rust, |_, _| {
            rust::check_code()?;
            rust::test()
        }),
        Rule::files(
            "lua format",
            |path| lua(path) && under(path, &["packages/sdk/"]),
            |files, _| crate::lua_format::check(files),
        ),
        Rule::files("pluto", pluto_lua, |files, _| lint::check_pluto(files)),
        Rule::text(
            "lua keywords",
            |path| {
                pluto_lua(path)
                    || lua(path) && under(path, &["crates/tools/templates/", "crates/studio/lua/"])
            },
            |files, _| crate::lua_keywords::check(files),
        ),
        Rule::text(
            "lua casing",
            |path| addon_lua(path) || lua(path) && under(path, &["crates/lua/", "packages/sdk/"]),
            |files, _| crate::lua_casing::check(files),
        ),
        Rule::text("rust magic numbers", rust_source, |files, _| {
            crate::rust_magic::check(files)
        }),
        Rule::text("rust padding lines", rust_source, |files, _| {
            crate::rust_padding::check(files)
        }),
        Rule::text("lua enums", addon_lua, |files, _| {
            crate::lua_enums::check(files)
        }),
        Rule::text("lua hot paths", addon_lua, |files, _| {
            crate::lua_hot_paths::check(files)
        }),
        Rule::text(
            "examples",
            |path| matches!(repo::extension(path), "md" | "mdx") && under(path, &["docs/"]),
            |files, _| crate::examples::check(files),
        ),
        Rule::whole("plugin api floor", plugin_code, |files, _| {
            crate::api_floor::check(files)
        }),
        Rule::whole(
            "addon manifests",
            |path| under(path, &["packages/addons/"]) && repo::extension(path) == "toml",
            |_, _| crate::addon_manifests::check(),
        ),
        Rule::whole(
            "sdk enums",
            |path| path == "crates/base/src/enums.rs" || path == "packages/sdk/library/astral.lua",
            |_, _| crate::lua_enums::sync_sdk(true),
        ),
        Rule::whole(
            "sdk wit",
            |path| path == "packages/sdk/astral.wit" || path == "packages/sdk/library/astral.lua",
            |_, _| crate::sdk_wit::run(true),
        ),
        Rule::whole(
            "sdk phoenix props",
            |path| {
                path == "packages/sdk/library/phoenix.lua"
                    || path == "crates/core/src/app/phoenix_nodes.rs"
                    || under(path, &["apps/web/public/screens/"])
            },
            |_, _| crate::phoenix_props::run(true),
        ),
        Rule::whole(
            "astral lsp",
            |path| lua(path) && under(path, &["packages/addons/"]) && !path.contains("/tests/"),
            |files, _| crate::lsp::check_errors(files),
        ),
        Rule::text(
            "json files",
            |path| repo::extension(path) == "json",
            |files, _| crate::json_files::check(files),
        ),
        Rule::text(
            "toml tables",
            |path| repo::extension(path) == "toml" && !path.starts_with("vendor/"),
            |files, _| crate::toml_tables::check(files),
        ),
        Rule::files(
            "taplo",
            |path| repo::extension(path) == "toml",
            |files, _| {
                let mut arguments = strings(&["lint"]);
                arguments.extend(files.iter().cloned());
                lint::taplo(&arguments)?;
                let mut arguments = strings(&["format", "--check"]);
                arguments.extend(files.iter().cloned());
                lint::taplo(&arguments)
            },
        ),
        Rule::text("typos", |_| true, |files, _| lint::typos(files)),
        Rule::whole("workflows", workflows::is_workflow_yaml, |files, _| {
            let existing: Vec<String> = files
                .iter()
                .filter(|file| repo::exists(file))
                .cloned()
                .collect();
            if existing.is_empty() {
                workflows::lint_all()
            } else {
                workflows::lint(&existing)
            }
        }),
        Rule::whole(
            "lua tests",
            |path| (under(path, &CORE_LUA) || under(path, &ADDON_LUA)) && !native(path),
            |_, work| test::test_changed_lua(work),
        ),
        Rule::whole(
            "signatures",
            |path| {
                under(
                    path,
                    &["packages/addons/plugins/", "packages/catalog/", "keys/"],
                )
            },
            |_, _| astral_tools_build::signing::verify_all(),
        ),
    ]
}

pub fn plan<'a>(
    rules: &'a [Rule],
    changed: &[String],
    exists: impl Fn(&str) -> bool,
) -> Vec<(&'a Rule, Vec<String>)> {
    let mut plan = Vec::new();

    for rule in rules {
        let affected: Vec<&String> = changed.iter().filter(|path| (rule.affects)(path)).collect();

        if affected.is_empty() {
            continue;
        }

        let files: Vec<String> = affected
            .into_iter()
            .filter(|path| exists(path))
            .cloned()
            .collect();

        if !files.is_empty() || !rule.file_scoped {
            plan.push((rule, files));
        }
    }

    plan
}

fn staged_files() -> Result<Vec<String>, String> {
    Ok(
        repo::git(&["diff", "--cached", "--name-only", "--diff-filter=ACMRD"])?
            .split_whitespace()
            .map(str::to_owned)
            .collect(),
    )
}

pub fn type_check_files(requested: &[String]) -> Result<Vec<String>, String> {
    if !requested.is_empty() {
        return Ok(requested
            .iter()
            .filter(|file| file.ends_with(".lua"))
            .cloned()
            .collect());
    }

    Ok(lint::pluto_files()?
        .into_iter()
        .filter(|file| file.starts_with("packages/addons/") && !file.contains("/tests/"))
        .collect())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("check")
        .boolean("staged")
        .boolean("fix")
        .boolean("types")
        .boolean("text")
        .parse(arguments)?;

    if flags.flag("types") {
        return crate::lsp::check_types(&type_check_files(&flags.rest)?);
    }

    let changed = if flags.flag("staged") {
        staged_files()?
    } else if flags.rest.is_empty() {
        let Some(files) = changes::changed_files() else {
            println!("check: no base commit, checking everything");
            lint::run(&[])?;
            return test::run(&[]);
        };

        files
    } else {
        flags.rest.clone()
    };

    if flags.flag("fix") {
        apply_fixes(&changed)?;
    }

    let mut rules = rules();

    if flags.flag("text") {
        rules.retain(Rule::is_text_only);
    }

    let plan = plan(&rules, &changed, repo::exists);

    if plan.is_empty() {
        println!("check: nothing to check");
        return Ok(());
    }

    let work = repo::scratch()?;

    for (rule, files) in plan {
        println!("check: {}", rule.name);
        (rule.run)(&files, &work.0).map_err(|error| format!("{}: {error}", rule.name))?;
    }

    Ok(())
}
