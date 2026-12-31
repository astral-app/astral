#![allow(clippy::missing_safety_doc)]

pub mod cache;
pub mod chat_names;
pub mod entities;
pub mod event_stream;
pub mod gateway_url;
pub mod gateway_watchdog;
pub mod gateway_zstd;
mod guild_index;
pub mod host_requests;

#[cfg(feature = "http")]
pub mod content_encoding;

#[cfg(feature = "http")]
pub mod http;

#[cfg(feature = "http")]
pub mod http3;

#[cfg(feature = "http")]
pub mod resolver;

#[cfg(feature = "http")]
mod ring_tls;

#[cfg(not(feature = "http"))]
#[path = "http_off.rs"]
pub mod http;

pub mod http_answer;
pub mod identity;
mod message_emoji;
pub mod missing;
pub mod multipart;
pub mod policy;
pub mod protobuf;
mod record_cache;
pub mod search;
pub mod session_credentials;
pub mod settings_override;
pub mod sink;
pub mod status;
pub mod strings;
pub mod synced_settings;
pub mod xxh64;
mod zstd_blocks;
