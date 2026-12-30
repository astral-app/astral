use crate::support::translations::{tr, tr_with};

pub const MANIFEST: &str = "AstralExtensions.toml";

const EXTENSION: &str = ".appex";

fn feature(extension: &str) -> &str {
    match extension.trim_end_matches(EXTENSION) {
        "Share" => tr("ASTRAL_FEATURE_SHARE"),
        "OpenInAstral" => tr("ASTRAL_FEATURE_SAFARI"),
        "BroadcastUpload" => tr("ASTRAL_FEATURE_SCREEN"),
        "LockscreenWidget" => tr("ASTRAL_FEATURE_WIDGETS"),
        other => other,
    }
}

pub fn title() -> &'static str {
    tr("ASTRAL_FEATURES_REMOVED_TITLE")
}

/// What an install without these app extensions can no longer do, in the user's language.
pub fn message(missing: &[String]) -> String {
    if missing.iter().any(|name| name == MANIFEST) {
        return tr("ASTRAL_FEATURES_UNKNOWN").to_owned();
    }

    let features: Vec<&str> = missing.iter().map(|name| feature(name)).collect();

    tr_with(
        "ASTRAL_FEATURES_REMOVED",
        &[("features", features.join("\n"))],
    )
}
