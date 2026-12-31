use crate::{InternalAddon, Languages};

fn nobody_gave(what: &str) -> ! {
    panic!("this program started without handing over {what}")
}

pub fn languages() -> Languages {
    nobody_gave("astral's texts")
}

pub fn internal_addons() -> &'static [InternalAddon] {
    nobody_gave("the internal addons")
}

pub fn api() -> String {
    nobody_gave("the API description")
}

pub fn permissions() -> &'static str {
    nobody_gave("the permissions")
}

pub fn introduced() -> &'static str {
    nobody_gave("the version of each API function")
}
