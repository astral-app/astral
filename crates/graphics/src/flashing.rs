//! Whether moving pictures flash more than the web's limit allows, on a phone held 30 centimetres away.
//! After WCAG 2.2, "Three flashes or below threshold".

use serde::Serialize;

/// The pictures are looked at in this many cells across and down, each the mean of the points in it.
pub const WIDE: usize = 16;

pub const HIGH: usize = 35;
pub const FRAMES_A_SECOND: usize = 30;

/// How far a frame may be off its time, as part of the time between two frames.
const UNEVEN: f64 = 0.36;
const GOLDEN: f64 = 0.618_033_988_749_895;

/// When a frame of a checked film is drawn, in seconds. No phone draws evenly, and in an even film a shader that
/// flashes as often as frames are drawn would stand still.
pub fn moment(frame: usize) -> f64 {
    let off = (frame as f64 * GOLDEN).fract().mul_add(2.0, -1.0);

    off.mul_add(UNEVEN, frame as f64).max(0.0) / FRAMES_A_SECOND as f64
}

const MOST_FLASHES: usize = 3;
const CHANGES_A_FLASH: usize = 2;
const LUMINANCE_STEP: f64 = 0.1;
const DARK_ENOUGH: f64 = 0.8;
const RED_STEP: f64 = 0.2;
const SATURATED: f64 = 0.8;
const BLACK: f64 = 0.001;
const WHITE_POINT: [f64; 2] = [0.1978, 0.4683];

const SCREEN_MM: [f64; 2] = [70.0, 150.0];

/// Ten degrees of the view from 30 centimetres away.
const VIEW_RADIUS_MM: f64 = 26.25;

/// A quarter of those ten degrees, 0.006 steradians.
const FLASHING_MM2: f64 = 540.0;

/// Some time in which the picture flashes more often than three times a second.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Flashing {
    pub from_s: f64,
    pub to_s: f64,
    pub flashes_a_second: usize,
    /// Whether it is the change to and from strong red that breaks the limit.
    pub red: bool,
}

#[derive(Clone, Copy)]
struct Seen {
    luminance: f64,
    chroma: [f64; 2],
    saturated: bool,
}

fn linear(value: u8) -> f64 {
    let value = f64::from(value) / 255.0;

    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn seen([red, green, blue]: [f64; 3]) -> Seen {
    let x = 0.4124 * red + 0.3576 * green + 0.1805 * blue;
    let luminance = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
    let z = 0.0193 * red + 0.1192 * green + 0.9505 * blue;
    let whole = x + 15.0 * luminance + 3.0 * z;
    let total = red + green + blue;

    Seen {
        luminance,
        chroma: if total < BLACK {
            WHITE_POINT
        } else {
            [4.0 * x / whole, 9.0 * luminance / whole]
        },
        saturated: total >= BLACK && red / total >= SATURATED,
    }
}

fn apart(left: [f64; 2], right: [f64; 2]) -> f64 {
    (left[0] - right[0]).hypot(left[1] - right[1])
}

#[derive(Clone, Copy, PartialEq)]
enum Going {
    Up,
    Down,
}

struct Cell {
    lowest: f64,
    highest: f64,
    going: Option<Going>,
    rest: Seen,
    brightness: Vec<usize>,
    reds: Vec<usize>,
}

impl Cell {
    fn new(first: Seen) -> Self {
        Self {
            lowest: first.luminance,
            highest: first.luminance,
            going: None,
            rest: first,
            brightness: Vec::new(),
            reds: Vec::new(),
        }
    }

    fn follow_brightness(&mut self, frame: usize, luminance: f64) {
        self.lowest = self.lowest.min(luminance);
        self.highest = self.highest.max(luminance);
        let rises = luminance - self.lowest >= LUMINANCE_STEP && self.lowest < DARK_ENOUGH;
        let falls = self.highest - luminance >= LUMINANCE_STEP && luminance < DARK_ENOUGH;

        if rises && self.going != Some(Going::Up) {
            self.going = Some(Going::Up);
            self.highest = luminance;
            self.brightness.push(frame);
        } else if falls && self.going != Some(Going::Down) {
            self.going = Some(Going::Down);
            self.lowest = luminance;
            self.brightness.push(frame);
        }

        match self.going {
            Some(Going::Up) => self.lowest = self.highest,
            Some(Going::Down) => self.highest = self.lowest,
            None => {}
        }
    }

    fn follow_red(&mut self, frame: usize, now: Seen) {
        let is_red_change = now.saturated != self.rest.saturated;

        if is_red_change && apart(now.chroma, self.rest.chroma) > RED_STEP {
            self.reds.push(frame);
            self.rest = now;
        } else if !is_red_change {
            self.rest = now;
        }
    }

    fn see(&mut self, frame: usize, now: Seen) {
        self.follow_brightness(frame, now.luminance);
        self.follow_red(frame, now);
    }
}

/// How many flashes end in the second up to each frame.
fn flashes(changes: &[usize], frames: usize) -> Vec<usize> {
    let mut counted = vec![0; frames];

    for (index, change) in changes.iter().enumerate() {
        let until = changes.get(index + 1).copied().unwrap_or(frames);

        for (frame, count) in counted.iter_mut().enumerate().take(until).skip(*change) {
            let first = changes[..=index].partition_point(|at| at + FRAMES_A_SECOND <= frame);
            *count = (index + 1 - first) / CHANGES_A_FLASH;
        }
    }

    counted
}

struct Field {
    wide: usize,
    high: usize,
    near: Vec<Vec<usize>>,
    needed: usize,
}

impl Field {
    fn new(wide: usize, high: usize) -> Self {
        let size = [SCREEN_MM[0] / wide as f64, SCREEN_MM[1] / high as f64];
        let near = (0..wide * high)
            .map(|centre| {
                (0..wide * high)
                    .filter(|other| {
                        let across = (centre % wide).abs_diff(other % wide) as f64 * size[0];
                        let down = (centre / wide).abs_diff(other / wide) as f64 * size[1];

                        across.hypot(down) <= VIEW_RADIUS_MM
                    })
                    .collect()
            })
            .collect();

        Self {
            wide,
            high,
            near,
            needed: (FLASHING_MM2 / (size[0] * size[1])).ceil() as usize,
        }
    }

    /// The most flashes a second that enough of any ten degrees shows at once.
    fn worst(&self, counts: &[usize]) -> usize {
        self.near
            .iter()
            .filter_map(|near| {
                let mut shown: Vec<usize> = near.iter().map(|cell| counts[*cell]).collect();
                shown.sort_unstable_by(|left, right| right.cmp(left));

                shown.get(self.needed - 1).copied()
            })
            .max()
            .unwrap_or(0)
    }
}

fn stretches(worst: &[usize], begins_s: f64, red: bool) -> Vec<Flashing> {
    let second = FRAMES_A_SECOND as f64;
    let mut found: Vec<Flashing> = Vec::new();
    let mut last = None;

    for (frame, flashes) in worst.iter().enumerate() {
        if *flashes <= MOST_FLASHES {
            continue;
        }

        let to_s = begins_s + frame as f64 / second;
        let from_s = begins_s + frame.saturating_sub(FRAMES_A_SECOND) as f64 / second;

        match found.last_mut() {
            Some(open) if last.is_some_and(|last| frame - last <= FRAMES_A_SECOND) => {
                open.to_s = to_s;
                open.flashes_a_second = open.flashes_a_second.max(*flashes);
            }
            _ => found.push(Flashing {
                from_s,
                to_s,
                flashes_a_second: *flashes,
                red,
            }),
        }

        last = Some(frame);
    }

    found
}

fn cell_means(frame: &[u8], points_wide: usize, field: &Field) -> Vec<Seen> {
    let across = points_wide / field.wide;
    let down = frame.len() / 3 / points_wide / field.high;

    (0..field.wide * field.high)
        .map(|cell| {
            let (left, top) = (cell % field.wide * across, cell / field.wide * down);
            let mut sum = [0.0; 3];

            for point in 0..across * down {
                let at = (top + point / across) * points_wide + left + point % across;

                for (channel, sum) in sum.iter_mut().enumerate() {
                    *sum += linear(frame[at * 3 + channel]);
                }
            }

            seen(sum.map(|sum| sum / (across * down) as f64))
        })
        .collect()
}

/// Finds where a clip flashes too often. Its frames follow each other 30 times a second, each `points_wide` by
/// `points_high` points of red, green and blue, whole multiples of `wide` by `high` cells.
pub fn find(
    clip: &[u8],
    [points_wide, points_high]: [usize; 2],
    [wide, high]: [usize; 2],
    begins_s: f64,
) -> Vec<Flashing> {
    let field = Field::new(wide, high);
    let mut frames = clip
        .chunks_exact(points_wide * points_high * 3)
        .map(|frame| cell_means(frame, points_wide, &field));

    let Some(first) = frames.next() else {
        return Vec::new();
    };

    let mut cells: Vec<Cell> = first.into_iter().map(Cell::new).collect();
    let mut length = 1;

    for frame in frames {
        for (cell, now) in cells.iter_mut().zip(frame) {
            cell.see(length, now);
        }

        length += 1;
    }

    let worst = |changes: fn(&Cell) -> &Vec<usize>| -> Vec<usize> {
        let counts: Vec<Vec<usize>> = cells
            .iter()
            .map(|cell| flashes(changes(cell), length))
            .collect();

        (0..length)
            .map(|frame| {
                let now: Vec<usize> = counts.iter().map(|counts| counts[frame]).collect();

                if now.iter().filter(|count| **count > MOST_FLASHES).count() < field.needed {
                    0
                } else {
                    field.worst(&now)
                }
            })
            .collect()
    };

    let mut found = stretches(&worst(|cell| &cell.brightness), begins_s, false);
    found.extend(stretches(&worst(|cell| &cell.reds), begins_s, true));
    found.sort_by(|left, right| left.from_s.total_cmp(&right.from_s));

    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECONDS: usize = 5;

    fn clip(color: impl Fn(usize, usize, usize) -> [u8; 3]) -> Vec<u8> {
        (0..SECONDS * FRAMES_A_SECOND)
            .flat_map(|frame| (0..WIDE * HIGH).map(move |cell| (frame, cell % WIDE, cell / WIDE)))
            .flat_map(|(frame, across, down)| color(frame, across, down))
            .collect()
    }

    fn is_on(frame: usize, times_a_second: usize) -> bool {
        (frame * times_a_second * 2 / FRAMES_A_SECOND).is_multiple_of(2)
    }

    fn found(color: impl Fn(usize, usize, usize) -> [u8; 3]) -> Vec<Flashing> {
        find(&clip(color), [WIDE, HIGH], [WIDE, HIGH], 0.0)
    }

    #[test]
    fn two_and_three_flashes_a_second_pass_and_four_and_ten_do_not() {
        for (times, passes) in [(2, true), (3, true), (4, false), (5, false), (10, false)] {
            let found = found(|frame, _, _| {
                if is_on(frame, times) {
                    [255; 3]
                } else {
                    [0; 3]
                }
            });
            assert_eq!(found.is_empty(), passes, "{times}: {found:?}");

            if let Some(flashing) = found.first() {
                assert!(!flashing.red);
                assert!(
                    flashing.flashes_a_second.abs_diff(times) <= 1,
                    "{flashing:?}"
                );
                assert!(flashing.to_s > 4.5);
            }
        }
    }

    #[test]
    fn a_red_flash_counts_even_when_it_is_hardly_brighter() {
        let found = found(|frame, _, _| {
            if is_on(frame, 5) {
                [150, 0, 0]
            } else {
                [66, 66, 66]
            }
        });

        assert!(found.iter().all(|flashing| flashing.red), "{found:?}");
        assert!(!found.is_empty());
    }

    #[test]
    fn a_flash_in_a_small_corner_and_a_slow_glow_pass() {
        assert_eq!(
            found(
                |frame, across, down| if across < 4 && down < 5 && is_on(frame, 10) {
                    [255; 3]
                } else {
                    [0; 3]
                }
            ),
            []
        );
        assert_eq!(
            found(|frame, across, _| {
                let turn = frame as f64 / 60.0 + across as f64 / 8.0;
                [(127.0 + 120.0 * (turn * std::f64::consts::TAU).sin()) as u8; 3]
            }),
            []
        );
    }

    #[test]
    fn a_flicker_too_weak_to_notice_passes() {
        assert_eq!(
            found(|frame, _, _| if is_on(frame, 10) { [80; 3] } else { [60; 3] }),
            []
        );
    }

    #[test]
    fn only_the_seconds_that_flash_are_named() {
        let found = found(|frame, _, _| {
            if (60..90).contains(&frame) && is_on(frame, 10) {
                [255; 3]
            } else {
                [0; 3]
            }
        });

        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].from_s >= 1.0 && found[0].to_s <= 4.1, "{found:?}");
    }
}
