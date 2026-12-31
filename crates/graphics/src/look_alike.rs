//! Whether two colours look the same to a person, by how large the marks are that wear them.
//! After Szafir, "Modeling Color Difference for Visualization Design", for half of all viewers.

const DEGREES_A_POINT: f64 = 0.03;

/// The smallest marks the model was tested with, in degrees of the view.
const SMALLEST_DEGREES: f64 = 1.0 / 3.0;

const LIGHTNESS: (f64, f64) = (5.08, 0.75);
const RED_GREEN: (f64, f64) = (5.34, 1.54);
const BLUE_YELLOW: (f64, f64) = (5.35, 2.87);
const WHITE: [f64; 3] = [0.950_47, 1.0, 1.088_83];
const LINEAR_BELOW: f64 = 0.008_856;

/// Text and marks of this many points, when nobody says how large they are.
pub const USUAL_POINTS: f64 = 16.0;

/// The hues tried for somebody whose colour is taken, in degrees.
const HUE_STEP: usize = 6;

const LIGHTER: [f64; 5] = [0.0, 12.0, -12.0, 20.0, -20.0];
const DARKEST: f64 = 20.0;
const LIGHTEST: f64 = 92.0;
const FULL_TURN: f64 = 360.0;

fn linear(channel: u32) -> f64 {
    let value = f64::from(channel & 0xFF) / 255.0;

    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn curve(value: f64) -> f64 {
    if value > LINEAR_BELOW {
        value.cbrt()
    } else {
        7.787 * value + 16.0 / 116.0
    }
}

fn lab(color: u32) -> [f64; 3] {
    let [red, green, blue] = [16, 8, 0].map(|shift| linear(color >> shift));
    let x = curve((0.412_456 * red + 0.357_576 * green + 0.180_438 * blue) / WHITE[0]);
    let y = curve((0.212_673 * red + 0.715_152 * green + 0.072_175 * blue) / WHITE[1]);
    let z = curve((0.019_334 * red + 0.119_192 * green + 0.950_304 * blue) / WHITE[2]);

    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

/// How different two colours look on marks of this many points. Below 1, half of all viewers see one colour.
pub fn difference(left: u32, right: u32, points: f64) -> f64 {
    let degrees = (points * DEGREES_A_POINT).max(SMALLEST_DEGREES);
    let (left, right) = (lab(left), lab(right));

    [LIGHTNESS, RED_GREEN, BLUE_YELLOW]
        .into_iter()
        .zip(left.into_iter().zip(right))
        .map(|((base, by_size), (left, right))| (left - right) / (base + by_size / degrees))
        .map(|steps| steps * steps)
        .sum::<f64>()
        .sqrt()
}

/// A colour by its hue in degrees, and its saturation and lightness from 0 to 100.
pub fn from_hsl(hue: f64, saturation: f64, lightness: f64) -> u32 {
    let (saturation, lightness) = (saturation / 100.0, lightness / 100.0);
    let chroma = saturation * lightness.min(1.0 - lightness);

    let channel = |offset: f64| {
        let step = (offset + hue / 30.0) % 12.0;

        (255.0 * (lightness - chroma * (step - 3.0).min(9.0 - step).clamp(-1.0, 1.0))).round()
            as u32
    };

    0xFF00_0000 | channel(0.0) << 16 | channel(8.0) << 8 | channel(4.0)
}

fn to_hsl(color: u32) -> [f64; 3] {
    let [red, green, blue] = [16, 8, 0].map(|shift| f64::from(color >> shift & 0xFF) / 255.0);
    let most = red.max(green).max(blue);
    let least = red.min(green).min(blue);
    let spread = most - least;
    let lightness = f64::midpoint(most, least);

    if spread == 0.0 {
        return [0.0, 0.0, lightness * 100.0];
    }

    let turn = if most == red {
        ((green - blue) / spread).rem_euclid(6.0)
    } else if most == green {
        (blue - red) / spread + 2.0
    } else {
        (red - green) / spread + 4.0
    };

    [
        turn * 60.0,
        100.0 * spread / (1.0 - (2.0 * lightness - 1.0).abs()),
        lightness * 100.0,
    ]
}

fn nearest(color: u32, taken: &[u32], points: f64) -> f64 {
    taken
        .iter()
        .map(|other| difference(color, *other, points))
        .fold(f64::INFINITY, f64::min)
}

/// The colour closest to `wanted` that nobody mistakes for a taken one, or the most different when all look like one.
pub fn apart_from(wanted: u32, taken: &[u32], points: f64) -> u32 {
    if nearest(wanted, taken, points) >= 1.0 {
        return wanted;
    }

    let [hue, saturation, lightness] = to_hsl(wanted);
    let candidates: Vec<(u32, f64)> = LIGHTER
        .iter()
        .flat_map(|change| {
            let lightness = (lightness + change).clamp(DARKEST, LIGHTEST);

            (0..FULL_TURN as usize)
                .step_by(HUE_STEP)
                .map(move |turn| from_hsl((hue + turn as f64) % FULL_TURN, saturation, lightness))
        })
        .map(|color| (color, nearest(color, taken, points)))
        .collect();

    candidates
        .iter()
        .filter(|(_, apart)| *apart >= 1.0)
        .min_by(|(left, _), (right, _)| {
            difference(wanted, *left, points).total_cmp(&difference(wanted, *right, points))
        })
        .or_else(|| {
            candidates
                .iter()
                .max_by(|(_, left), (_, right)| left.total_cmp(right))
        })
        .map_or(wanted, |(color, _)| *color)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PEOPLE: usize = 14;
    const CHATS: usize = 100;

    fn alike(colors: &[u32]) -> usize {
        colors
            .iter()
            .enumerate()
            .map(|(index, color)| {
                colors[index + 1..]
                    .iter()
                    .filter(|other| difference(*color, **other, USUAL_POINTS) < 1.0)
                    .count()
            })
            .sum()
    }

    fn hues(chat: usize) -> impl Iterator<Item = u32> {
        (0..PEOPLE).map(move |person| {
            let mixed = ((chat * PEOPLE + person) as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            from_hsl(((mixed >> 32) % 360) as f64, 100.0, 70.0)
        })
    }

    #[test]
    fn close_hues_look_the_same_and_far_ones_do_not() {
        assert!(difference(0xFFFF_6666, 0xFFFF_7066, USUAL_POINTS) < 1.0);
        assert!(difference(0xFFFF_6666, 0xFF66_66FF, USUAL_POINTS) > 3.0);
        assert!(
            difference(0xFF80_8080, 0xFF90_9090, 60.0) > difference(0xFF80_8080, 0xFF90_9090, 10.0)
        );
    }

    #[test]
    fn a_color_survives_the_way_through_hue_and_back() {
        for color in [0xFFFF_6666, 0xFF12_AB34, 0xFF80_8080, 0xFF5B_6EE1] {
            let [hue, saturation, lightness] = to_hsl(color);
            assert_eq!(from_hsl(hue, saturation, lightness), color);
        }
    }

    #[test]
    fn far_fewer_people_look_alike_once_their_colors_are_spread() {
        let (mut before, mut after) = (0, 0);

        for chat in 0..CHATS {
            let wanted: Vec<u32> = hues(chat).collect();
            let mut spread: Vec<u32> = Vec::new();

            for color in &wanted {
                spread.push(apart_from(*color, &spread, USUAL_POINTS));
            }

            before += alike(&wanted);
            after += alike(&spread);
        }

        println!("pairs that look alike in {CHATS} chats: {before} before, {after} after");
        assert!(before > 3 * CHATS, "{before}");
        assert!(after * 20 < before, "{after} of {before}");
    }

    #[test]
    fn a_color_nobody_has_stays_as_it_is() {
        assert_eq!(
            apart_from(0xFFFF_6666, &[0xFF66_66FF], USUAL_POINTS),
            0xFFFF_6666
        );
    }
}
