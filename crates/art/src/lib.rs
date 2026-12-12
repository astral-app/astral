pub mod elf;
pub mod hooker_class;
pub mod trampoline;

#[cfg(target_os = "android")]
mod method;
#[cfg(target_os = "android")]
mod registry;
#[cfg(target_os = "android")]
mod runtime;
#[cfg(target_os = "android")]
mod runtime_hooks;
#[cfg(target_os = "android")]
mod symbols;

#[cfg(target_os = "android")]
pub use method::{ArtMethod, Layout};
#[cfg(target_os = "android")]
pub use runtime::{Device, hook, install};
