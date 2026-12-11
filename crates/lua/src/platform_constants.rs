use std::path::{Path, PathBuf};

pub const PLATFORMS: [&str; 2] = ["ios", "android"];
const NAMES: [(&str, &str); 2] = [("ios", "ASTRAL_IOS"), ("android", "ASTRAL_ANDROID")];

pub const fn current() -> &'static str {
    if cfg!(target_os = "android") {
        "android"
    } else {
        "ios"
    }
}

pub const PLATFORM_FIELD: &str = "astral.platform";

fn mentions(source: &[u8], name: &str) -> bool {
    source
        .windows(name.len())
        .any(|window| window == name.as_bytes())
}

pub fn uses_constants(source: &[u8]) -> bool {
    mentions(source, PLATFORM_FIELD) || NAMES.iter().any(|(_, name)| mentions(source, name))
}

pub fn with_defines(source: &[u8], platform: &str) -> Vec<u8> {
    let mut defined = String::new();

    for (owner, name) in NAMES {
        defined.push_str(&format!("$define {name} = {} ", owner == platform));
    }

    let mut code = defined.into_bytes();
    code.extend_from_slice(source);

    code
}

pub fn source_for(source: &[u8], platform: &str) -> Vec<u8> {
    if uses_constants(source) {
        with_defines(source, platform)
    } else {
        source.to_vec()
    }
}

pub fn bytecode_file(source: &Path, platform: &str) -> PathBuf {
    source.with_extension(format!("{platform}.luac"))
}
