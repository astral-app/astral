use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use astral_supply::PERMISSIONS;

use crate::starters::starter_named;
use crate::{
    addon_manifests, create, dev, lua_icons, lua_permissions, plugin_tests, sdk_files, signing,
    third_party,
};

pub const USAGE: &str = "usage: astral-dev <command>
  create [--template decorator|sheet|command|interceptor] [--name <name>] [--author <name>] [--dir <directory>] <id like you.my-plugin>
  create --template theme|icon-pack|emoji-pack|font-pack|sound-pack|shader|bundle [--name <name>] [--author <name>] [--dir <directory>] <id like my-theme>
  test [<plugin folder> ...]       run each plugin's tests/*.lua against astral's Pluto
  lint [<folder or theme.toml> ...]  check an addon of any type; for plugins also modules, permissions, res:// images and settings.toml
  format [<folder or file> ...]    space, wrap and indent the code
  lsp [--check <files>]            the astral language server on stdio: diagnostics, completion, hover, formatting
  dap                              a Debug Adapter Protocol server on stdio for the VS Code debugger
  editor folder <file> | save <file> | push|test|lint <file>
                                   what the VS Code extension runs: plugin actions by file
  keygen [<repo dir>]              write repo-signing.pem and repo-signing.pub
  sign [--key <pem> | --keyless] [<repo dir>]  compile and sign every addon in the repo, then index.toml
  link --url <index.toml URL> [--public <pub> | --github <owner/repo>] [--name <name>]
  status | push <folder> | watch <folder> | eval <id> <lua> | logs [-f] | restart | network ...
                                   talk to a device with Developer mode on (set DEVICE)";

const DEVICE_COMMANDS: [&str; 13] = [
    "status", "push", "watch", "eval", "logs", "restart", "network", "host", "enable", "disable",
    "theme", "pair", "backup",
];

fn folders(arguments: &[String]) -> Vec<PathBuf> {
    if arguments.is_empty() {
        return vec![PathBuf::from(".")];
    }

    arguments.iter().map(PathBuf::from).collect()
}

fn name_of(folder: &Path) -> String {
    signing::read_manifest(folder)
        .map_or_else(|_| folder.display().to_string(), |manifest| manifest.id)
}

fn test(arguments: &[String]) -> Result<(), String> {
    for folder in folders(arguments) {
        let count = plugin_tests::run_folder(&folder)?;
        println!("{}: {count} test files passed", name_of(&folder));
    }

    Ok(())
}

fn compile_problems(folder: &Path) -> Result<Vec<String>, String> {
    let manifest = signing::read_manifest(folder)?;
    let mut problems = Vec::new();

    for module in signing::plugin_modules(folder)? {
        let source =
            std::fs::read(folder.join(&module)).map_err(|error| format!("{module}: {error}"))?;

        if let Err(error) = signing::compile_lua(&format!("={}/{module}", manifest.id), &source) {
            problems.push(error);
        }
    }

    Ok(problems)
}

fn lint_folder(
    folder: &Path,
    map: &std::collections::BTreeMap<String, String>,
    methods: &std::collections::BTreeMap<String, String>,
    images: &BTreeSet<String>,
) -> Result<Vec<String>, String> {
    if let Some(kind) = addon_manifests::kind_of(folder) {
        return Ok(addon_manifests::addon_problems(kind, folder)?
            .into_iter()
            .map(|problem| format!("{}: {problem}", folder.display()))
            .collect());
    }

    let manifest = signing::read_manifest(folder)?;
    let declared: BTreeSet<String> = manifest.permissions.iter().cloned().collect();
    let mut source = String::new();
    lua_permissions::plugin_sources(folder, &mut source)?;
    let mut problems = compile_problems(folder)?;
    problems.extend(crate::settings_schema::folder_problems(folder)?);
    problems.extend(crate::setting_keys::problems(folder));
    problems.extend(astral_core::lua::plugins::capability::problems(
        &manifest.permissions,
    ));
    let missing = lua_permissions::missing_permissions(map, &declared, &source)
        .into_iter()
        .chain(lua_permissions::missing_method_permissions(
            methods, &declared, &source,
        ));

    for (call, needed) in missing {
        problems.push(format!(
            "{call} needs \"{needed}\" in manifest.toml permissions"
        ));
    }

    for image in lua_icons::unknown_images(images, &source) {
        problems.push(format!("res://{image} is not one of Phoenix's images"));
    }

    Ok(problems
        .into_iter()
        .map(|problem| format!("{}: {problem}", manifest.id))
        .collect())
}

fn lint(arguments: &[String]) -> Result<(), String> {
    let map = lua_permissions::parse_map(PERMISSIONS.get())?;
    let methods = lua_permissions::parse_node_methods(sdk_files::NODE_PERMISSIONS)?;
    let images: BTreeSet<String> = sdk_files::RES_IMAGES.lines().map(str::to_owned).collect();
    let mut problems = Vec::new();

    for folder in folders(arguments) {
        problems.extend(lint_folder(&folder, &map, &methods, &images)?);
    }

    if problems.is_empty() {
        println!("no problems");
        return Ok(());
    }

    Err(problems.join("\n"))
}

fn starts_without_code(arguments: &[String]) -> bool {
    let after = arguments
        .iter()
        .position(|argument| argument == "--template")
        .and_then(|at| arguments.get(at + 1).map(String::as_str));
    let joined = arguments
        .iter()
        .find_map(|argument| argument.strip_prefix("--template="));

    after
        .or(joined)
        .is_some_and(|name| starter_named(name).is_some())
}

fn create(arguments: &[String]) -> Result<(), String> {
    let mut forwarded = arguments.to_vec();
    let has_directory = arguments
        .iter()
        .any(|argument| argument == "--dir" || argument.starts_with("--dir="));

    if let Some(id) = arguments.last().filter(|_| !has_directory) {
        let folder = if starts_without_code(arguments) {
            "."
        } else {
            id.rsplit('.').next().unwrap_or(id)
        };
        forwarded.splice(0..0, ["--dir".to_owned(), folder.to_owned()]);
    }

    if !arguments
        .iter()
        .any(|argument| argument == "--author" || argument.starts_with("--author="))
    {
        forwarded.splice(0..0, ["--author".to_owned(), author_name()]);
    }

    create::run(&forwarded)
}

fn author_name() -> String {
    let from_repository = gix::discover(".").ok().and_then(|repository| {
        repository
            .config_snapshot()
            .string("user.name")
            .map(|name| name.to_string())
    });

    let from_globals = || {
        gix::config::File::from_globals()
            .ok()
            .and_then(|config| config.string("user.name").map(|name| name.to_string()))
    };

    from_repository
        .or_else(from_globals)
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "you".into())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let Some((command, rest)) = arguments.split_first() else {
        return Err(USAGE.into());
    };

    match command.as_str() {
        "create" => create(rest),
        "test" => test(rest),
        "phone-test" => crate::phone_bench::run(rest),
        "lint" => lint(rest),
        "lsp" => crate::lsp::run_with_commands(
            rest,
            crate::repo::version(),
            Some(crate::editor::command),
        ),
        "dap" => crate::dap::run(),
        "editor" => crate::editor::run(rest),
        "keygen" | "sign" | "link" => {
            let mut forwarded = vec![command.clone()];
            forwarded.extend_from_slice(rest);
            third_party::run(&forwarded)
        }
        name if DEVICE_COMMANDS.contains(&name) => dev::run(arguments),
        "help" | "--help" | "-h" => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}
