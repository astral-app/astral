#![allow(clippy::missing_safety_doc)]

use astral_diagnostics as diagnostics;
use astral_discord as discord;
use astral_graphics as render;
use astral_lua as lua;
use astral_network as network;
use astral_support as support;
use astral_wire as wire;
use workspace_hack as _;

pub mod app;
pub mod plugins;
pub mod settings;
