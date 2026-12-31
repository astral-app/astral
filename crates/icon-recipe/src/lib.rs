mod color;

#[cfg(feature = "png")]
mod files;

mod mask;
mod paint;
mod recipe;

#[cfg(feature = "png")]
pub use files::restyled_png;

pub use paint::{Picture, restyled};
pub use recipe::{Fill, Inside, Recipe, Shadow};
