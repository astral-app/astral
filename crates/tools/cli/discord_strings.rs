use std::collections::BTreeMap;

pub use astral_core::discord::strings::{Locales, module_and_locale, unpack};
use std::io::Read;
use std::path::Path;

use crate::flags::Flags;
use crate::repo;

const DATA: &str = "PhoenixFatClient.framework/Data/";
const PACK: &str = "strings.pack";
const DICTIONARY_PREFIX: &str = "zstd-dict-";
const PUBLIC: [&str; 4] = ["apps", "web", "public", "discord-strings"];
const LISTING: [&str; 6] = [
    "apps",
    "web",
    "src",
    "playground",
    "discord-strings",
    "locales.toml",
];

fn read_data(path: &Path) -> Result<(Vec<u8>, Vec<u8>), String> {
    let label = path.display().to_string();
    let file = std::fs::File::open(path).map_err(|error| format!("{label}: {error}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| format!("{label}: {error}"))?;
    let names: Vec<String> = archive
        .file_names()
        .filter_map(Result::ok)
        .filter(|name| name.contains(DATA))
        .map(std::borrow::Cow::into_owned)
        .collect();
    let mut read = |wanted: &dyn Fn(&str) -> bool| -> Result<Vec<u8>, String> {
        let name = names
            .iter()
            .find(|name| wanted(name.rsplit('/').next().unwrap_or_default()))
            .ok_or_else(|| format!("{label} has no Phoenix strings data"))?
            .clone();
        let mut contents = Vec::new();
        archive
            .by_name(&name)
            .map_err(|error| error.to_string())?
            .read_to_end(&mut contents)
            .map_err(|error| error.to_string())?;
        Ok(contents)
    };
    let pack = read(&|file| file == PACK)?;
    let dictionary = read(&|file| file.starts_with(DICTIONARY_PREFIX) && file.ends_with(".zdict"))?;

    Ok((pack, dictionary))
}

pub fn listing(locales: &Locales) -> String {
    let names: String = locales
        .keys()
        .map(|locale| format!("\t\"{locale}\",\n"))
        .collect();

    format!("locales = [\n{names}]\n")
}

fn write(locales: &Locales) -> Result<(), String> {
    let root = repo::path(&PUBLIC);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).map_err(|error| error.to_string())?;

    for (locale, strings) in locales {
        let packed = postcard::to_stdvec(strings).map_err(|error| error.to_string())?;
        std::fs::write(root.join(format!("{locale}.bin")), packed)
            .map_err(|error| error.to_string())?;
    }

    let listing_path = repo::path(&LISTING);
    if let Some(parent) = listing_path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    std::fs::write(listing_path, listing(locales)).map_err(|error| error.to_string())
}

pub fn read_locales(ipa: &Path) -> Result<Locales, String> {
    let (pack, dictionary) = read_data(ipa)?;

    unpack(&pack, &dictionary)
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("discord-strings")
        .string("ipa", "")
        .parse(arguments)?;
    let ipa = flags.get("ipa");

    if ipa.is_empty() {
        return Err("usage: astral discord-strings --ipa <Discord.ipa>".into());
    }

    let (pack, dictionary) = read_data(Path::new(&ipa))?;
    let locales = unpack(&pack, &dictionary)?;
    write(&locales)?;
    println!(
        "wrote {} locales, {} to {} strings each",
        locales.len(),
        locales.values().map(BTreeMap::len).min().unwrap_or(0),
        locales.values().map(BTreeMap::len).max().unwrap_or(0)
    );

    Ok(())
}
