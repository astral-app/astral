pub mod addon_test;
mod bridge;
pub mod bridge_log;
mod busy;
pub mod came_from;
pub mod chain;
mod chaos;
mod choices;
mod controls;
mod crawl;
pub mod data_package;
pub mod delivery;
mod device;
mod dress;
mod har;
pub mod hunt;
mod input;
mod introduced;
mod journal;
pub mod judge;
mod laid_over;
mod library;
pub mod page_loop;
mod pages;
mod photos;
mod picking;
mod pictures;
pub mod pinned;
mod plugin_test;
mod refreshed;
pub mod requests;
mod rest;
mod routes;
mod scenario;

mod score;
mod scrambled;
mod server_settings;
mod session;
pub mod silence;
mod simulator;
pub mod spoken;
mod sprung;
mod store;
mod suggest;
mod theme;
mod theme_choice;
pub mod timeline;
pub mod together;
mod uploads;
mod voice;
pub mod walk;
mod web;
pub mod web_answers;
mod why;

pub use astral_world::{Object, ObjectPlace, Pace};
pub use bridge::{Ask, PhoneBridge};
pub use chaos::Chaos;
pub use device::{App, Device};
pub use dress::{ANDROID, Captured, IPHONE};
pub use har::{Exchange, Har, KeptAnswer};
pub use input::Input;
pub use journal::{Cause, Difference, Journal, Listed, Look, NodeChange, PastFrame};
pub use library::Library;

pub use plugin_test::{
    ObservedCall, name_of as step_name, write_hunted_phone_test, write_hunted_test,
    write_plugin_test,
};

pub use rest::{keep_pushed_in_sheets, uncover};
pub use routes::{ANDROID_CAPTURE, Motion, SCREENS, Screen, Touch};
pub use scenario::{Heard, Written, write_scenario};
pub use web::WebAnswer;

pub use session::{Phone, Pressed, Pumped, Route, Start};
pub use simulator::{Frame, Network, ObjectChange, Setup, Simulator, Tick};
pub use why::{By, Change, Step, Why};

const NAMES: &str = include_str!("names.txt");

pub fn property_names() -> Vec<Option<String>> {
    NAMES.lines().map(|name| Some(name.to_owned())).collect()
}
