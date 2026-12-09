#![allow(clippy::missing_safety_doc)]

use astral_diagnostics as diagnostics;
use astral_discord as discord;
use astral_graphics as render;
use astral_network as network;
use astral_support as support;
use astral_wire as wire;
use workspace_hack as _;

pub mod api;
pub mod bridge;
pub mod debugger;
pub mod enums;
pub mod handle;
pub mod host;
pub mod json;
pub mod platform_constants;
pub mod plugins;
pub mod protobuf;
pub mod runtime;
pub mod sandbox;
pub mod shared_text;
pub mod stripped_lines;

pub const API_VERSION: crate::plugins::package::ApiVersion = crate::plugins::package::ApiVersion::new(0, 1, 60);
