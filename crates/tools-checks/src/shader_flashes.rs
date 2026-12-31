use std::sync::mpsc::channel;

use astral_core::render::flashing::{FRAMES_A_SECOND, Flashing, find};
use astral_shader_painter::Painter;

/// Half as many cells across and down as the studio looks at, which is what one processor can paint.
const CELLS: [usize; 2] = [8, 17];

const SCREEN: [f32; 2] = [390.0, 844.0];
const FIRST_S: usize = 60;
const LATER_S: usize = 3;

/// Moments up to an hour in, so a shader cannot wait until the check is over.
const LATER: [f64; 8] = [97.0, 211.0, 463.0, 887.0, 1361.0, 2003.0, 2789.0, 3541.0];

/// The strongest contrasts a theme can give: light with dark, and red with dark and with light.
const COLORS: [[u32; 4]; 2] = [
    [0xFFFF_FFFF, 0xFF00_0000, 0xFFFF_FFFF, 0xFF00_0000],
    [0xFFFF_0000, 0xFF00_0000, 0xFFFF_0000, 0xFFFF_FFFF],
];

const HELPERS: usize = 4;

struct Part {
    begins_s: f64,
    seconds: usize,
}

fn parts() -> Vec<Part> {
    let first = (0..FIRST_S).step_by(FIRST_S / HELPERS).map(|second| Part {
        begins_s: second.saturating_sub(1) as f64,
        seconds: FIRST_S / HELPERS + 1,
    });

    first
        .chain(LATER.map(|begins_s| Part {
            begins_s,
            seconds: LATER_S,
        }))
        .collect()
}

fn part_flashes(
    source: &str,
    speed: f64,
    colors: &[u32],
    part: &Part,
    busy: bool,
) -> Result<Vec<Flashing>, String> {
    let mut painter = Painter::new(source, colors)?;

    if busy && !painter.reads_chat() {
        return Ok(Vec::new());
    }

    let mut clip = Vec::new();

    for frame in 0..part.seconds * FRAMES_A_SECOND {
        let seconds = part.begins_s + frame as f64 / FRAMES_A_SECOND as f64;

        if busy {
            painter.in_busy_chat(seconds);
        }

        clip.extend(painter.picture(seconds * speed, CELLS, SCREEN)?);
    }

    Ok(find(&clip, CELLS, CELLS, part.begins_s))
}

/// Where a shader flashes too often at the speed its addon gives it, in the first minute and at later moments.
pub fn flashes(source: &str, speed: f64) -> Result<Vec<Flashing>, String> {
    let parts = parts();
    let (send, receive) = channel();

    std::thread::scope(|scope| {
        for helper in 0..HELPERS {
            let (send, parts) = (send.clone(), &parts);

            scope.spawn(move || {
                for part in parts.iter().skip(helper).step_by(HELPERS) {
                    for (colors, busy) in COLORS
                        .iter()
                        .flat_map(|colors| [(colors, false), (colors, true)])
                    {
                        let _ = send.send(part_flashes(source, speed, colors, part, busy));
                    }
                }
            });
        }
    });
    drop(send);

    let mut found = Vec::new();

    for part in receive {
        found.extend(part?);
    }

    found.sort_by(|left, right| left.from_s.total_cmp(&right.from_s));

    Ok(found)
}

/// What to tell the author of a shader that flashes, or one nobody can check.
pub fn problem(source: &str, speed: f64) -> Option<String> {
    match flashes(source, speed) {
        Err(reason) => Some(format!("cannot be checked for flashes: {reason}")),
        Ok(found) => found.first().map(|flashing| {
            format!(
                "flashes{} {} times a second after {:.1} seconds, and more than three can trigger a seizure",
                if flashing.red { " red" } else { "" },
                flashing.flashes_a_second,
                flashing.from_s,
            )
        }),
    }
}
