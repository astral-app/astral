use std::path::{Path, PathBuf};

pub const FOLDER: &str = "name-fonts";
const ASSETS: &str = "https://discord.com/assets/";
const MAX_FONT_BYTES: u64 = 1024 * 1024;

/// Discord's display name fonts: the file its iOS app asks for and the same font on its website.
pub const FONTS: [(&str, &str); 12] = [
    ("sakura-400-normal.ttf", "33d4f12a85e1f736"),
    ("jellybean-400-normal.ttf", "e6f5f44abb520735"),
    ("modern-500-medium.ttf", "c560709c3470bb66"),
    ("medieval-400-normal.ttf", "52b541f86401a5b6"),
    ("8bit-400-normal.ttf", "69c735ca5c604de7"),
    ("vampyre-400-normal.ttf", "8f20cb550d739cea"),
    ("tempo-600-semibold.ttf", "27b34a77ba5d693e"),
    ("monkeybars-700-bold.ttf", "45ef50dce38a931a"),
    ("mainframe-700-bold.ttf", "4841dace333e9054"),
    ("headbang-400-normal.ttf", "c00df4f25667809b"),
    ("journal-700-bold.ttf", "aa59ae54ce7e540a"),
    ("pricedown-700-bold.ttf", "a7bafac436428e6c"),
];

/// The downloaded copy of a font Discord asks for by its file name.
pub fn downloaded(state: &Path, file: &str) -> Option<PathBuf> {
    FONTS
        .iter()
        .find(|(name, _)| *name == file)
        .map(|(name, _)| state.join(FOLDER).join(name))
        .filter(|path| path.is_file())
}

/// Fetches the fonts that are not there yet, and tells whether any can be used.
pub fn collect(state: &Path, fetch: impl Fn(&str) -> Option<Vec<u8>>) -> bool {
    let mut usable = false;

    for (file, asset) in FONTS {
        usable |= downloaded(state, file).is_some()
            || fetch(&format!("{ASSETS}{asset}.woff2"))
                .and_then(|font| wuff::decompress_woff2(&font).ok())
                .is_some_and(|font| {
                    crate::support::files::write_atomically(&state.join(FOLDER).join(file), &font)
                });
    }

    usable
}

pub fn download(state: &Path) -> bool {
    collect(state, |url| {
        crate::network::http::fetch_https(url, MAX_FONT_BYTES)
    })
}
