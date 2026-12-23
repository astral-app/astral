use core::ffi::c_char;

use astral_base::bridge::{AstralRustString, bytes, path};
use astral_base::files::list_directory;

const MOD_FOLDERS: [(&[u8], &str); 7] = [
    (b"enmity", "Enmity"),
    (b"vendetta", "Vendetta"),
    (b"pyoncord", "Bunny"),
    (b"bunny", "Bunny"),
    (b"revenge", "Revenge"),
    (b"kettu", "Kettu"),
    (b"aliucord", "Aliucord"),
];

pub fn leftover_mods(entries: &[Vec<u8>]) -> Vec<&'static str> {
    let mut names = Vec::new();

    for entry in entries {
        let folder = entry.to_ascii_lowercase();

        for (key, name) in MOD_FOLDERS {
            if folder == key && !names.contains(&name) {
                names.push(name);
            }
        }
    }

    names
}

pub fn marker(directory: &std::path::Path) -> String {
    let names = leftover_mods(&list_directory(directory));

    if names.is_empty() {
        return String::new();
    }

    format!("leftover data from {}", names.join(", "))
}
