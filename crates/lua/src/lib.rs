#![allow(clippy::missing_safety_doc)]

use astral_base as support;
use astral_diagnostics as diagnostics;
use astral_discord as discord;
use astral_discord as network;
use astral_graphics as render;
use astral_wire as wire;

pub mod api;
pub mod branches;
pub mod bytecode_check;
pub mod callbacks;
pub mod codecs;
pub mod compiler;
pub mod debugger;
pub mod enums;
pub mod error_trace;
pub mod fn_keyword;
pub mod frozen;
pub mod handle;
pub mod host;
pub mod instrument;
pub mod json;
pub mod libraries;
pub mod live_values;
pub mod missing_fields;
pub mod origins;
pub mod pins;
pub mod platform_constants;
pub mod plugins;
pub mod protobuf;
pub mod runtime;
pub mod sandbox;
pub mod shared_text;
mod state;
mod watched;

pub const API_VERSION: crate::plugins::package::ApiVersion =
    crate::plugins::package::ApiVersion::new(0, 45, 0);
