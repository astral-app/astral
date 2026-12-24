use std::collections::BTreeSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use astral_core::app::ipa_patches::{self, Patches};

use astral_core::app::ipa_recipe::{
    Code, DIGEST_SIZE, EXTENSION, Entry, PAGE_SIZE, Recipe, SIGNATURE_EXTENSION, digest,
    signed_message,
};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signer, SigningKey};
use zip::{CompressionMethod, ZipArchive};

use crate::ipa_archive::{self as archive, Ipa};
use crate::macho;
use crate::signing;

const USAGE: &str =
    "usage: astral ipa-recipe <astral.ipa>... | --sign <astral.ipa-recipe | astral.ipa-patches>...";

const SIGN: &str = "--sign";
const HEADER_64: usize = 32;
const HASH_SHA256: u8 = 2;
const SLOT_CODE_DIRECTORY: u32 = 0;
const FILE_KIND_MASK: u32 = 0o170_000;
const SYMBOLIC_LINK: u32 = 0o120_000;
const PERMISSIONS: u32 = 0o7777;
const DEFAULT_MODE: u32 = 0o644;

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn big(data: &[u8], offset: usize) -> Option<usize> {
    Some(u32::from_be_bytes(data.get(offset..offset + 4)?.try_into().ok()?) as usize)
}

fn page_hashes(signature: &[u8], limit: usize) -> Option<std::ops::Range<usize>> {
    let directory = (0..big(signature, 8)?).find_map(|index| {
        let entry = 12 + index * 8;

        (big(signature, entry)? == SLOT_CODE_DIRECTORY as usize)
            .then(|| big(signature, entry + 4))
            .flatten()
    })?;
    let fields = signature.get(directory..)?;
    let slots = big(fields, 28)?;
    let start = directory + big(fields, 16)?;
    let end = start + slots * DIGEST_SIZE;

    (*fields.get(36)? as usize == DIGEST_SIZE
        && *fields.get(37)? == HASH_SHA256
        && 1usize << *fields.get(39)? == PAGE_SIZE
        && slots == limit.div_ceil(PAGE_SIZE)
        && end <= signature.len())
    .then_some(start..end)
}

pub fn code(data: &[u8]) -> Option<Code> {
    let file = macho::parse(data).ok()?;
    let signature = macho::code_signature_blob(data)?;
    let limit = (signature.as_ptr() as usize).checked_sub(data.as_ptr() as usize)?;
    let trailer = data.get(limit..)?;
    let hashes = page_hashes(trailer, limit)?;
    let commands_end = HEADER_64 + file.commands_size as usize;

    let space = match file.first_section_offset() {
        u32::MAX => commands_end,
        offset => offset as usize,
    };

    let header = data.get(..space)?;
    let used = header.iter().rposition(|byte| *byte != 0)? + 1;

    let code = Code {
        header: header[..used].to_vec(),
        header_space: space as u64,
        limit: limit as u64,
        before_hashes: trailer[..hashes.start].to_vec(),
        after_hashes: trailer[hashes.end..].to_vec(),
    };

    (code.restore(data.to_vec()).as_deref() == Some(data)).then_some(code)
}

fn discord_build(info: &plist::Dictionary) -> Result<String, String> {
    ["AstralDiscordBuild", "CFBundleVersion"]
        .into_iter()
        .map(|key| archive::text(info, key))
        .find(|build| !build.is_empty())
        .ok_or_else(|| "the app has no CFBundleVersion".into())
}

fn entries(path: &Path) -> Result<Vec<Entry>, String> {
    let mut archive = ZipArchive::new(File::open(path).map_err(failure)?).map_err(failure)?;
    let mut names = BTreeSet::new();
    let mut entries = Vec::with_capacity(archive.len());

    for index in 0..archive.len() {
        let mut file = archive.by_index(index).map_err(failure)?;
        let name = file.name().map_err(failure)?.into_owned();
        let mode = file.unix_mode().unwrap_or(DEFAULT_MODE);

        if mode & FILE_KIND_MASK == SYMBOLIC_LINK {
            return Err(format!("{name} is a symbolic link"));
        }

        if !names.insert(name.clone()) {
            return Err(format!("{name} is in the IPA twice"));
        }

        let deflated = match file.compression() {
            CompressionMethod::Deflated => true,
            CompressionMethod::Stored => false,
            other => return Err(format!("{name} is compressed with {other}")),
        };

        let offset = file
            .data_start()
            .ok_or_else(|| format!("{name} has no data offset"))?;
        let compressed = file.compressed_size();
        let mut data = Vec::new();
        file.read_to_end(&mut data).map_err(failure)?;
        entries.push(Entry {
            name,
            mode: mode & PERMISSIONS,
            size: data.len() as u64,
            digest: digest(&data),
            offset,
            compressed,
            deflated,
            code: code(&data),
        });
    }

    Ok(entries)
}

pub fn describe(path: &Path) -> Result<Recipe, String> {
    let mut ipa = Ipa::open(path)?;
    let app = ipa.app()?;

    Ok(Recipe {
        discord_build: discord_build(&ipa.info(&app)?)?,
        ipa_size: std::fs::metadata(path).map_err(failure)?.len(),
        app,
        entries: entries(path)?,
    })
}

pub fn write(path: &Path) -> Result<PathBuf, String> {
    let recipe = describe(path)?;
    let encoded = recipe.encode()?;

    if Recipe::decode(&encoded).as_ref() != Some(&recipe) {
        return Err(format!(
            "the recipe of {} does not read back",
            path.display()
        ));
    }

    let mut output = path.as_os_str().to_owned();
    output.push(EXTENSION);
    let output = PathBuf::from(output);
    std::fs::write(&output, encoded).map_err(failure)?;

    Ok(output)
}

pub fn sign(path: &Path, key: &SigningKey) -> Result<PathBuf, String> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let contents = std::fs::read(path).map_err(failure)?;

    let (message, readable) = if let Some(ipa) = name.strip_suffix(EXTENSION) {
        (
            signed_message(ipa, &contents),
            Recipe::decode(&contents).is_some(),
        )
    } else if let Some(ipa) = name.strip_suffix(ipa_patches::EXTENSION) {
        (
            ipa_patches::signed_message(ipa, &contents),
            Patches::decode(&contents).is_some(),
        )
    } else {
        return Err(format!(
            "the name ends in neither {EXTENSION} nor {}",
            ipa_patches::EXTENSION
        ));
    };

    if !readable {
        return Err("this is neither a recipe nor a patch list".into());
    }

    let signature = key.sign(&message).to_bytes();
    let mut output = path.as_os_str().to_owned();
    output.push(SIGNATURE_EXTENSION);
    let output = PathBuf::from(output);
    std::fs::write(&output, STANDARD.encode(signature)).map_err(failure)?;

    Ok(output)
}

fn run_each(
    paths: &[String],
    make: impl Fn(&Path) -> Result<PathBuf, String>,
) -> Result<(), String> {
    if paths.is_empty() {
        return Err(USAGE.into());
    }

    for path in paths {
        let output = make(Path::new(path)).map_err(|error| format!("{path}: {error}"))?;
        println!("created {}", output.display());
    }

    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments {
        [option, recipes @ ..] if option == SIGN => {
            let key = signing::private_key(&signing::default_signing_key())?;
            run_each(recipes, |path| sign(path, &key))
        }
        ipas => run_each(ipas, write),
    }
}
