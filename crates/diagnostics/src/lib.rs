#![allow(clippy::missing_safety_doc)]

pub mod apple;

#[cfg(unix)]
pub mod crash_capture;

pub mod disk_full;
pub mod env_report;
pub mod environment;
pub mod exit_record;
pub mod frame_blame;
pub mod freeze_trace;
pub mod launch_guard;
pub mod leftover_mods;
pub mod macho;
pub mod metrickit;
pub mod phoenix_elf;
pub mod privacy;
pub mod reports;
pub mod stack;

pub use astral_base::{build_expiry, locate, open_tables, phoenix_gate};
