use std::collections::BTreeMap;

use astral_core::diagnostics::locate::{AstralImageView, largest_caller};
use serde::Deserialize;

const CHECKED: &str = include_str!("../../../packages/release/checked-screens.toml");
/// Code that builds the same screen moves by a few percent between builds; a rebuilt screen by far more.
const TOLERATED_PERCENT: u64 = 10;
const WHOLE_PERCENT: u64 = 100;

/// A Discord screen astral adds to, as it was whenever someone saw astral work on it.
#[derive(Deserialize, Clone, Debug)]
pub struct CheckedScreen {
    /// A name only this screen's code uses.
    pub names: String,
    /// The Discord builds it was checked on, and how large the code that builds it was, in bytes.
    pub builds: BTreeMap<String, u64>,
}

impl CheckedScreen {
    fn has_seen(&self, size: u64) -> bool {
        self.builds
            .values()
            .any(|seen| size.abs_diff(*seen) * WHOLE_PERCENT <= seen * TOLERATED_PERCENT)
    }

    fn history(&self) -> String {
        self.builds
            .iter()
            .map(|(build, size)| format!("{size} on build {build}"))
            .collect::<Vec<String>>()
            .join(", ")
    }
}

pub fn checked() -> Result<BTreeMap<String, CheckedScreen>, String> {
    toml::from_str(CHECKED)
        .map_err(|error| format!("Failed to read packages/release/checked-screens.toml: {error}"))
}

pub fn sizes(phoenix: &[u8], checked: &BTreeMap<String, CheckedScreen>) -> BTreeMap<String, u64> {
    let view = AstralImageView {
        image: phoenix.as_ptr(),
        length: phoenix.len(),
        slide: 0,
        file: 1,
    };

    checked
        .iter()
        .filter_map(|(screen, known)| Some((screen.clone(), largest_caller(&view, &known.names)?)))
        .collect()
}

/// The screens Discord has rebuilt since they were last checked on a phone.
pub fn rebuilt(
    checked: &BTreeMap<String, CheckedScreen>,
    sizes: &BTreeMap<String, u64>,
) -> Vec<String> {
    checked
        .iter()
        .filter_map(|(screen, known)| match sizes.get(screen) {
            Some(size) if known.has_seen(*size) => None,
            Some(size) => Some(format!(
                "{screen}: {size} bytes of code; checked with {}",
                known.history()
            )),
            None => Some(format!(
                "{screen}: nothing builds it any more, or it lost the name `{}`",
                known.names
            )),
        })
        .collect()
}

pub fn report(rebuilt: &[String]) -> String {
    if rebuilt.is_empty() {
        return String::new();
    }

    format!(
        "\nDiscord rebuilt screens astral adds to. Open each one on a phone with this build, fix what broke, and add the build and its size to `packages/release/checked-screens.toml`:\n\n- {}\n",
        rebuilt.join("\n- ")
    )
}
