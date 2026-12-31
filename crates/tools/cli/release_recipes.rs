use std::path::Path;

use astral_tools_build::curl::{bearer, curl};
use astral_tools_build::hex;
use sha2::{Digest, Sha256};

use crate::pack_pictures::{RETRIES, token};

const UPLOAD: &str = "https://api.astral.llc/v1/recipes";
const USAGE: &str = "usage: astral store-recipes <astral.ipa-recipe | astral.ipa-recipe.sig>...";

fn send(token: &str, path: &str) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    let name = Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("{path} has no usable name"))?;
    let headers = [
        bearer(token),
        format!("x-sha256: {}", hex::lower(&Sha256::digest(bytes))),
    ];
    let address = format!("{UPLOAD}/{name}");
    let mut arguments = vec!["--fail"];
    arguments.extend(RETRIES);
    arguments.extend(["--upload-file", path, &address]);

    curl(&headers, &arguments)
        .map(drop)
        .map_err(|problem| format!("{name}: {problem}"))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    if arguments.is_empty() {
        return Err(USAGE.into());
    }

    let token = token()?;

    arguments.iter().try_for_each(|path| send(&token, path))
}
