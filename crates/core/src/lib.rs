#![allow(clippy::missing_safety_doc)]

pub use astral_base as support;
pub use astral_diagnostics as diagnostics;
pub use astral_discord as discord;
pub use astral_discord as network;
pub use astral_graphics as render;
pub use astral_lua as lua;
pub use astral_wire as wire;

pub mod app;
pub mod plugins;
pub mod settings;
