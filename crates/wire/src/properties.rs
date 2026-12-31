use core::ffi::{CStr, c_char};
use core::ptr::{addr_of, addr_of_mut};
use core::sync::atomic::{AtomicBool, Ordering};

include!(concat!(env!("OUT_DIR"), "/properties.rs"));

pub static mut WIRE_PROPERTIES: AstralWireProperties = FALLBACK;

pub fn current() -> AstralWireProperties {
    unsafe { addr_of!(WIRE_PROPERTIES).read() }
}

/// The number of a property this Discord build doesn't have. No batch uses it, so nothing matches it, and
/// `Out` leaves such properties out of what astral sends.
pub const ABSENT: u16 = u16::MAX;

/// Without these astral can neither find its places in Discord nor draw anything that works.
const ESSENTIAL: [&str; 13] = [
    "accessibilityId",
    "background",
    "color",
    "direction",
    "fontSize",
    "height",
    "on",
    "padding",
    "press",
    "spans",
    "text",
    "uri",
    "width",
];

static ANY_ABSENT: AtomicBool = AtomicBool::new(false);
static REFUSED: AtomicBool = AtomicBool::new(false);

/// What a Discord build's own list of names gave.
#[derive(Debug, Default)]
pub struct Resolution {
    pub found: usize,
    pub absent: Vec<&'static str>,
}

impl Resolution {
    /// The first absent property that astral can't work without.
    pub fn refusal(&self) -> Option<&'static str> {
        self.absent
            .iter()
            .copied()
            .find(|name| ESSENTIAL.contains(name))
    }
}

pub fn any_absent() -> bool {
    ANY_ABSENT.load(Ordering::Relaxed)
}

/// Whether this Discord build lacks a property astral can't work without, so its screens stay as they are.
pub fn refused() -> bool {
    REFUSED.load(Ordering::Relaxed)
}

fn replace(properties: AstralWireProperties, resolution: &Resolution) {
    unsafe { addr_of_mut!(WIRE_PROPERTIES).write(properties) };
    ANY_ABSENT.store(!resolution.absent.is_empty(), Ordering::Relaxed);
    REFUSED.store(resolution.refusal().is_some(), Ordering::Relaxed);
    super::composer::set_event_kinds(properties.press, properties.change_text);
}

fn position(names: &[*const c_char], wanted: &str) -> Option<u16> {
    names
        .iter()
        .take(usize::from(ABSENT))
        .position(|name| {
            !name.is_null() && unsafe { CStr::from_ptr(*name) }.to_bytes() == wanted.as_bytes()
        })
        .map(|index| index as u16)
}

pub fn astral_wire_reset_properties() {
    replace(FALLBACK, &Resolution::default());
}

pub unsafe fn astral_wire_resolve_properties(
    names: *const *const c_char,
    count: usize,
) -> Resolution {
    let names = if names.is_null() || count == 0 {
        &[][..]
    } else {
        unsafe { core::slice::from_raw_parts(names, count) }
    };

    remember_all_names(names);
    let mut properties = FALLBACK;
    let mut resolution = Resolution::default();

    for (index, name) in NAMES.iter().enumerate() {
        let found = position(names, name);
        properties.set(index, found.unwrap_or(ABSENT));

        match found {
            Some(_) => resolution.found += 1,
            None => resolution.absent.push(name),
        }
    }

    replace(properties, &resolution);

    resolution
}

static ALL_NAMES: std::sync::RwLock<Option<std::collections::HashMap<String, u16>>> =
    std::sync::RwLock::new(None);

fn remember_all_names(names: &[*const c_char]) {
    let table = names
        .iter()
        .take(usize::from(u16::MAX) + 1)
        .enumerate()
        .filter(|(_, name)| !name.is_null())
        .map(|(index, name)| {
            (
                unsafe { CStr::from_ptr(*name) }
                    .to_string_lossy()
                    .into_owned(),
                index as u16,
            )
        })
        .collect();
    let mut known = ALL_NAMES
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    if known.as_ref().is_some_and(|known| *known != table) {
        super::property_kinds::forget();
    }

    *known = Some(table);
}

pub fn resolve_names(names: &[Option<String>]) -> Resolution {
    let owned: Vec<Option<std::ffi::CString>> = names
        .iter()
        .map(|name| {
            name.as_deref()
                .and_then(|name| std::ffi::CString::new(name).ok())
        })
        .collect();
    let pointers: Vec<*const c_char> = owned
        .iter()
        .map(|name| {
            name.as_ref()
                .map_or(core::ptr::null(), |name| name.as_ptr())
        })
        .collect();

    unsafe { astral_wire_resolve_properties(pointers.as_ptr(), pointers.len()) }
}

pub fn name_of(id: u16) -> Option<&'static str> {
    if id == ABSENT {
        return None;
    }

    let properties = current();

    NAMES
        .iter()
        .enumerate()
        .find(|(index, _)| properties.get(*index) == Some(id))
        .map(|(_, name)| *name)
}

pub const NAMES_FILE: &str = "properties.json";

pub fn all_names() -> Vec<Option<String>> {
    let table = ALL_NAMES
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut names: Vec<Option<String>> = Vec::new();

    for (name, id) in table.iter().flatten() {
        let index = usize::from(*id);

        if names.len() <= index {
            names.resize(index + 1, None);
        }

        names[index] = Some(name.clone());
    }

    names
}

pub fn names_json() -> String {
    serde_json::to_string(&all_names()).unwrap_or_default()
}

pub fn has_names() -> bool {
    ALL_NAMES
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some()
}

pub fn property_named(name: &str) -> Option<u16> {
    ALL_NAMES
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()?
        .get(name)
        .copied()
}
