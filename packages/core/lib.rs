#![allow(clippy::missing_safety_doc)]

use workspace_hack as _;

pub mod app;
pub use astral_diagnostics as diagnostics;
pub use astral_discord as discord;
pub use astral_lua as lua;
pub use astral_network as network;
pub mod plugins;
pub use astral_graphics as render;
pub mod settings;
pub use astral_support as support;
pub use astral_wire as wire;
