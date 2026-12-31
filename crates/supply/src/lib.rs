//! What astral says in every language, the description of its API and its internal addons change far more often than the
//! code that reads them. The crate `astral-data` holds them, only whole programs contain it, and each hands them over
//! here when it starts. A changed word then compiles that crate and the programs again, and nothing in between.

use std::sync::OnceLock;

#[cfg(not(any(target_os = "ios", target_os = "android", target_family = "wasm")))]
pub mod repository;

#[cfg(any(target_os = "ios", target_os = "android", target_family = "wasm"))]
#[path = "forgotten.rs"]
mod repository;

/// Between the keys and between the texts of a language, which come in the same order.
pub const SEPARATOR: char = '\0';

pub struct Languages {
    pub names: &'static [&'static str],
    pub keys: fn() -> String,
    /// The texts of a language in the order of the keys, empty where it has none.
    pub texts: fn(&str) -> Option<String>,
}

pub type File = (&'static str, &'static [u8]);

pub struct InternalAddon {
    pub name: &'static str,
    /// Its files by their path in the addon's folder, sorted.
    pub files: &'static [File],
}

/// Something a program hands over. A test, which hands over nothing, reads it from the repository.
pub struct Supply<T: 'static> {
    given: OnceLock<T>,
    otherwise: fn() -> T,
}

impl<T> Supply<T> {
    const fn new(otherwise: fn() -> T) -> Self {
        Self {
            given: OnceLock::new(),
            otherwise,
        }
    }

    /// Only the first one counts.
    pub fn give(&self, value: T) {
        let _ = self.given.set(value);
    }

    pub fn get(&self) -> &T {
        self.given.get_or_init(self.otherwise)
    }
}

pub static LANGUAGES: Supply<Languages> = Supply::new(repository::languages);

pub static INTERNAL_ADDONS: Supply<&'static [InternalAddon]> =
    Supply::new(repository::internal_addons);

pub static API: Supply<fn() -> String> = Supply::new(|| repository::api);
pub static PERMISSIONS: Supply<&'static str> = Supply::new(repository::permissions);
pub static INTRODUCED: Supply<&'static str> = Supply::new(repository::introduced);

/// `astral.lua`, unpacked for whoever needs it once.
pub fn api() -> String {
    API.get()()
}

/// `astral.lua`, kept for programs that look things up in it all the time.
pub fn kept_api() -> &'static str {
    static TEXT: OnceLock<String> = OnceLock::new();

    TEXT.get_or_init(api)
}
