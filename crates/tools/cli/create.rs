use std::path::{Path, PathBuf};

use astral_addon_rules::AddonKind;
use regex::Regex;

use crate::flags::Flags;
use crate::repo;
use crate::starters::{Starter, starter_named};

const TEST_STRINGS: &str = include_str!("../templates/strings.lua");

pub struct Template {
    pub name: &'static str,
    main: &'static str,
    test: &'static str,
    strings: &'static str,
    permissions: &'static [&'static str],
}

macro_rules! template {
    ($name:literal, $permissions:expr) => {
        Template {
            name: $name,
            main: include_str!(concat!("../templates/", $name, "/main.lua")),
            test: include_str!(concat!("../templates/", $name, "/test.lua")),
            strings: include_str!(concat!("../templates/", $name, "/en-US.toml")),
            permissions: $permissions,
        }
    };
}

pub const TEMPLATES: [Template; 4] = [
    template!("decorator", &[]),
    template!("sheet", &["ui.dialogs"]),
    template!("command", &["commands"]),
    template!("interceptor", &["net.discord"]),
];

const USAGE: &str = "usage: astral create [--template decorator|sheet|command|interceptor] [--name <name>] [--author <name>] [--dir <directory>] <id like astral.my-plugin>
       astral create --template theme|icon-pack|emoji-pack|font-pack|sound-pack|shader|bundle [--name <name>] [--author <name>] [--dir <directory>] <id like my-theme>";

pub fn template(name: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|template| template.name == name)
}

pub fn files(
    template: &Template,
    id: &str,
    slug: &str,
    name: &str,
    author: &str,
) -> Vec<(String, String)> {
    let fill = |text: &str| text.replace("SLUG", slug).replace("NAME", name);

    vec![
        (
            "manifest.toml".to_owned(),
            manifest(id, name, author, template.permissions),
        ),
        ("main.lua".to_owned(), fill(template.main)),
        ("i18n/en-US.toml".to_owned(), fill(template.strings)),
        (
            format!("tests/{slug}-test.lua"),
            format!("{TEST_STRINGS}{}", fill(template.test)),
        ),
    ]
}

pub fn manifest(id: &str, name: &str, author: &str, permissions: &[&str]) -> String {
    format!(
        "id = {id:?}\nname = {name:?}\ndescription = \"Describe what {name} does in one sentence.\"\nversion = \"0.0.1\"\nmin_api_version = \"0.0.0\"\nicon = \"IconPuzzle\"\nmain = \"main.lua\"\npermissions = {permissions:?}\n\n[[authors]]\nname = {author:?}\n"
    )
}

pub fn sdk(arguments: &[String]) -> Result<(), String> {
    match arguments
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["enums"] => crate::lua_enums::sync_sdk(false),
        ["enums", "--check"] => crate::lua_enums::sync_sdk(true),
        ["introduced"] => astral_tools_checks::introduced::run(false),
        ["introduced", "--check"] => astral_tools_checks::introduced::run(true),
        ["wit"] => astral_tools_checks::sdk_wit::run(false),
        ["wit", "--check"] => astral_tools_checks::sdk_wit::run(true),
        ["phoenix"] => astral_tools_checks::phoenix_props::run(false),
        ["phoenix", "--check"] => astral_tools_checks::phoenix_props::run(true),
        ["discord-types", rest @ ..] => crate::discord_types::generate(
            &rest
                .iter()
                .map(|text| (*text).to_owned())
                .collect::<Vec<_>>(),
        ),
        ["discord-api", rest @ ..] => crate::discord_api::generate(
            &rest
                .iter()
                .map(|text| (*text).to_owned())
                .collect::<Vec<_>>(),
        ),
        _ => Err(
            "usage: astral sdk <enums [--check]|introduced [--check]|wit [--check]|phoenix [--check]|discord-types <openapi.json>|discord-api <openapi.json>>"
                .into(),
        ),
    }
}

fn name_or(given: &str, slug: &str) -> String {
    if !given.is_empty() {
        return given.to_owned();
    }

    slug.split('-')
        .map(|word| {
            let mut characters = word.chars();
            characters
                .next()
                .map(|first| first.to_uppercase().chain(characters).collect())
                .unwrap_or_default()
        })
        .collect::<Vec<String>>()
        .join(" ")
}

fn write(target: &Path, contents: &[u8]) -> Result<(), String> {
    std::fs::create_dir_all(target.parent().unwrap_or(Path::new("/")))
        .map_err(|error| error.to_string())?;
    std::fs::write(target, contents).map_err(|error| error.to_string())
}

fn start(starter: &Starter, flags: &Flags) -> Result<(), String> {
    let pattern = Regex::new(r"^[a-z0-9]+(-[a-z0-9]+)*$").expect("pattern");

    let [id] = flags.rest.as_slice() else {
        return Err(USAGE.into());
    };

    if !pattern.is_match(id) {
        return Err(USAGE.into());
    }

    let given = flags.get("dir");

    let parent = if given.is_empty() {
        repo::path(&["packages", "addons", starter.folder])
    } else {
        PathBuf::from(given)
    };

    let target = starter.path(&parent, id);

    if target.exists() {
        return Err(format!("{} already exists", target.display()));
    }

    let root = if starter.kind == AddonKind::Theme {
        &parent
    } else {
        &target
    };

    for (path, contents) in
        starter.files(id, &name_or(&flags.get("name"), id), &flags.get("author"))
    {
        write(&root.join(path), &contents)?;
    }

    println!("created {}", target.display());

    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("create")
        .string("name", "")
        .string("author", "adrian")
        .string("dir", "")
        .string("template", "decorator")
        .parse(arguments)?;
    let wanted = flags.get("template");

    if let Some(starter) = starter_named(&wanted) {
        return start(starter, &flags);
    }

    let chosen = template(&wanted).ok_or(USAGE)?;
    let pattern = Regex::new(r"^[a-z0-9]+(\.[a-z0-9-]+)+$").expect("pattern");

    let [id] = flags.rest.as_slice() else {
        return Err(USAGE.into());
    };

    if !pattern.is_match(id) {
        return Err(USAGE.into());
    }

    let slug = id.rsplit('.').next().unwrap_or(id);
    let name = name_or(&flags.get("name"), slug);

    let in_repository = flags.get("dir").is_empty();

    let folder = if in_repository {
        repo::path(&["packages", "addons", "plugins", slug])
    } else {
        PathBuf::from(flags.get("dir"))
    };

    if folder.exists() {
        return Err(format!("{} already exists", folder.display()));
    }

    let created = files(chosen, id, slug, &name, &flags.get("author"));

    for (path, contents) in created {
        write(&folder.join(path), contents.as_bytes())?;
    }

    println!("created {}", folder.display());

    if in_repository {
        println!("next: astral test, then astral sign");
    }

    Ok(())
}
