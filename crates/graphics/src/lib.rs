#![allow(clippy::missing_safety_doc)]

#[cfg(feature = "graphics")]
pub mod convert;

#[cfg(not(feature = "graphics"))]
#[path = "convert_off.rs"]
pub mod convert;

pub mod cutout;

#[cfg(all(feature = "graphics", any(target_os = "ios", target_os = "macos")))]
mod system_decoder;

#[cfg(feature = "highlight")]
pub mod highlight;

#[cfg(not(feature = "highlight"))]
#[path = "highlight_off.rs"]
pub mod highlight;

#[cfg(feature = "graphics")]
pub mod image;

#[cfg(all(feature = "graphics", not(target_os = "ios")))]
pub mod picture_file;

#[cfg(feature = "graphics")]
pub mod typeface;

#[cfg(not(feature = "graphics"))]
#[path = "image_off.rs"]
pub mod image;

pub mod image_assets;

#[cfg(feature = "lottie")]
pub mod lottie;

#[cfg(feature = "graphics")]
pub mod svg;

#[cfg(not(feature = "graphics"))]
#[path = "svg_off.rs"]
pub mod svg;

pub mod flashing;
pub mod look_alike;
pub mod progress_ring;
pub use astral_shader as shader;
pub mod swatch;
pub mod tooltip;
