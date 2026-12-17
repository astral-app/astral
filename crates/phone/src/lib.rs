mod bridge;
mod device;
mod session;

pub use bridge::{Ask, PhoneBridge};
pub use device::Device;
pub use session::{Phone, Pressed, Pumped, Start};

const NAMES: &str = include_str!("names.txt");

pub fn property_names() -> Vec<Option<String>> {
    NAMES.lines().map(|name| Some(name.to_owned())).collect()
}
