use crate::algorithm::pixel_grid::round_value_to_pixel_grid;
use crate::config::Config;
use crate::node::SizingMode;
use crate::numeric::{inexact_equals, is_defined};

fn is_compatible_size(
    mode: SizingMode,
    available: f32,
    last_mode: SizingMode,
    last_available: f32,
    last_computed: f32,
    margin: f32,
    scale: f32,
) -> bool {
    if mode == last_mode {
        if available == last_available && available.abs() < f32::MAX / 4.0 {
            return true;
        }
        let effective = if scale == 0.0 {
            available
        } else {
            round_value_to_pixel_grid(f64::from(available), f64::from(scale), false, false)
        };
        let effective_last = if scale == 0.0 {
            last_available
        } else {
            round_value_to_pixel_grid(f64::from(last_available), f64::from(scale), false, false)
        };
        if inexact_equals(effective, effective_last) {
            return true;
        }
    }
    let size = available - margin;
    if mode == SizingMode::StretchFit {
        return inexact_equals(size, last_computed);
    }
    mode == SizingMode::FitContent
        && (last_mode == SizingMode::MaxContent
            || (last_mode == SizingMode::FitContent
                && last_available > available
                && is_defined(size)))
        && (last_computed <= size || inexact_equals(size, last_computed))
}

pub fn can_use_cached_measurement(
    width_mode: SizingMode,
    available_width: f32,
    height_mode: SizingMode,
    available_height: f32,
    last_width_mode: SizingMode,
    last_available_width: f32,
    last_height_mode: SizingMode,
    last_available_height: f32,
    last_computed_width: f32,
    last_computed_height: f32,
    margin_row: f32,
    margin_column: f32,
    config: &Config,
) -> bool {
    if last_computed_height < 0.0 || last_computed_width < 0.0 {
        return false;
    }
    let scale = config.point_scale_factor();
    is_compatible_size(
        width_mode,
        available_width,
        last_width_mode,
        last_available_width,
        last_computed_width,
        margin_row,
        scale,
    ) && is_compatible_size(
        height_mode,
        available_height,
        last_height_mode,
        last_available_height,
        last_computed_height,
        margin_column,
        scale,
    )
}
