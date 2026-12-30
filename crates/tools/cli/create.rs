use std::path::{Path, PathBuf};

use regex::Regex;

use crate::flags::Flags;
use crate::repo;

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

const USAGE: &str = "usage: astral create [--template decorator|sheet|command|interceptor] [--name <name>] [--author <name>] [--dir <directory>] <id like astral.my-plugin>";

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

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("create")
        .string("name", "")
        .string("author", "adrian")
        .string("dir", "")
        .string("template", "decorator")
        .parse(arguments)?;
    let chosen = template(&flags.get("template")).ok_or(USAGE)?;
    let pattern = Regex::new(r"^[a-z0-9]+(\.[a-z0-9-]+)+$").expect("pattern");

    let [id] = flags.rest.as_slice() else {
        return Err(USAGE.into());
    };

    if !pattern.is_match(id) {
        return Err(USAGE.into());
    }

    let slug = id.rsplit('.').next().unwrap_or(id);
    let mut name = flags.get("name");

    if name.is_empty() {
        name = slug
            .split('-')
            .map(|word| {
                let mut characters = word.chars();
                characters
                    .next()
                    .map(|first| first.to_uppercase().chain(characters).collect())
                    .unwrap_or_default()
            })
            .collect::<Vec<String>>()
            .join(" ");
    }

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
        let target = folder.join(path);
        std::fs::create_dir_all(target.parent().unwrap_or(Path::new("/")))
            .map_err(|error| error.to_string())?;
        std::fs::write(target, contents).map_err(|error| error.to_string())?;
    }

    println!("created {}", folder.display());

    if in_repository {
        println!("next: astral test, then astral sign");
    }

    Ok(())
}
