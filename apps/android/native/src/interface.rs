pub mod capture;
pub mod composer;
pub mod cutout_overlay;
pub mod dialogs;
pub mod documents;
pub mod fps_overlay;
mod gles;
pub mod media_editor;

#[cfg_attr(not(target_os = "android"), path = "interface/motion_unavailable.rs")]
pub mod motion;

pub mod navigation_back;
pub mod phone_clock;
pub mod picture_in_picture;
pub mod plugin_sheet;
pub mod power_saving;
pub mod reduced_motion;
pub mod screen_geometry;
pub mod screen_mirror;
pub mod scroll_frames;
pub mod shader_view;
pub mod tooltips;
pub mod touch_areas;
mod vulkan_canvas;
pub mod window_controls;
