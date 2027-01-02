use std::f64::consts::TAU;
use std::sync::OnceLock;

use crate::swatch::{over, square_png, unpack};

const PIXELS: u32 = 84;
const LINE: f64 = 7.0;
const STOP_HALF: f64 = 11.0;
const STOP_CORNER: f64 = 4.0;
const TRACK_COLOR: u32 = 0x5580_8080;
const FILL_COLOR: u32 = 0xFF58_65F2;
const STEP_PERCENT: u8 = 5;
const STEPS: usize = 21;
const SHORTEST_PERCENT: u8 = 10;

static PICTURES: [OnceLock<Vec<u8>>; STEPS] = [const { OnceLock::new() }; STEPS];

/// The ring an install shows: as much of it filled as is done, around a square that stops it.
pub fn png(percent: Option<u8>) -> &'static [u8] {
    let shown = percent.unwrap_or(0).clamp(SHORTEST_PERCENT, 100) / STEP_PERCENT;

    PICTURES[usize::from(shown)].get_or_init(|| draw(f64::from(shown * STEP_PERCENT) / 100.0))
}

fn coverage(distance_inside: f64) -> f64 {
    (distance_inside + 0.5).clamp(0.0, 1.0)
}

fn round_square(x: f64, y: f64) -> f64 {
    let outside = |offset: f64| (offset.abs() - STOP_HALF + STOP_CORNER).max(0.0);

    coverage(STOP_CORNER - outside(x).hypot(outside(y)))
}

fn arc(x: f64, y: f64, radius: f64, done: f64) -> f64 {
    let turn = x.atan2(-y).rem_euclid(TAU);
    let end = done * TAU;
    let past_end = (turn - end).min(TAU - turn) * radius;

    if done >= 1.0 || turn <= end {
        1.0
    } else {
        coverage(-past_end)
    }
}

fn draw(done: f64) -> Vec<u8> {
    let center = f64::from(PIXELS) / 2.0;
    let radius = center - LINE / 2.0 - 1.0;
    let (track, fill) = (unpack(TRACK_COLOR), unpack(FILL_COLOR));
    let mut rows = Vec::with_capacity((PIXELS * (PIXELS * 4 + 1)) as usize);

    for row in 0..PIXELS {
        rows.push(0);

        for column in 0..PIXELS {
            let (x, y) = (
                f64::from(column) + 0.5 - center,
                f64::from(row) + 0.5 - center,
            );
            let line = coverage(LINE / 2.0 - (x.hypot(y) - radius).abs());
            let under = over(track, line, [0.0; 4]);
            let filled = (line * arc(x, y, radius, done)).max(round_square(x, y));
            let pixel = over(fill, filled, under);

            rows.extend(pixel[..3].iter().map(|value| value.round() as u8));
            rows.push((pixel[3] * 255.0).round() as u8);
        }
    }

    square_png(PIXELS, &rows)
}

#[cfg(test)]
mod tests {
    use super::{PIXELS, png};

    #[test]
    fn fills_as_the_install_goes_on() {
        assert!(png(None).starts_with(&[0x89, b'P', b'N', b'G']));
        assert_eq!(png(None), png(Some(3)));
        assert_ne!(png(Some(50)), png(Some(75)));
        assert_eq!(png(Some(100)), png(Some(200)));
        assert!(png(None).len() > (PIXELS * PIXELS * 4) as usize);
    }
}
