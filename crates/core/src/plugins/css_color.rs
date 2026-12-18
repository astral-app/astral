const OPAQUE: f64 = 255.0;
const OKLCH_FULL_CHROMA: f64 = 0.4;
const OKLAB_FULL_AXIS: f64 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

#[derive(Clone, Copy)]
enum Space {
    Srgb,
    SrgbLinear,
    Oklab,
    Oklch,
    Hsl,
}

fn channel(text: &str, scale: f64) -> Option<f64> {
    let text = text.trim();

    if text == "none" {
        return Some(0.0);
    }

    match text.strip_suffix('%') {
        Some(percent) => percent
            .trim()
            .parse::<f64>()
            .ok()
            .map(|value| value / 100.0 * scale),
        None => text.parse::<f64>().ok(),
    }
}

fn hue(text: &str) -> Option<f64> {
    let text = text.trim();

    let degrees = if let Some(turns) = text.strip_suffix("turn") {
        turns.parse::<f64>().ok()? * 360.0
    } else if let Some(radians) = text.strip_suffix("rad") {
        radians.parse::<f64>().ok()?.to_degrees()
    } else if text == "none" {
        0.0
    } else {
        text.trim_end_matches("deg").parse::<f64>().ok()?
    };

    Some(degrees.rem_euclid(360.0))
}

fn alpha(text: Option<&str>) -> Option<f64> {
    text.map_or(Some(1.0), |text| channel(text, 1.0))
        .map(|value| value.clamp(0.0, 1.0))
}

fn arguments(inner: &str) -> (Vec<&str>, Option<&str>) {
    let (colour, opacity) = match inner.split_once('/') {
        Some((colour, opacity)) => (colour, Some(opacity.trim())),
        None => (inner, None),
    };

    let parts: Vec<&str> = colour
        .split(|character: char| character == ',' || character.is_whitespace())
        .filter(|part| !part.is_empty())
        .collect();

    match (parts.as_slice(), opacity) {
        ([first, second, third, fourth], None) => (vec![first, second, third], Some(fourth)),
        _ => (parts, opacity),
    }
}

fn top_level_commas(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;

    for (index, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&text[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }

    parts.push(&text[start..]);
    parts
}

fn to_linear(value: f64) -> f64 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn to_gamma(value: f64) -> f64 {
    if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

fn oklab_to_linear(lightness: f64, green_red: f64, blue_yellow: f64) -> [f64; 3] {
    let long = (lightness + 0.396_337_777_4 * green_red + 0.215_803_757_3 * blue_yellow).powi(3);
    let medium = (lightness - 0.105_561_345_8 * green_red - 0.063_854_172_8 * blue_yellow).powi(3);
    let short = (lightness - 0.089_484_177_5 * green_red - 1.291_485_548 * blue_yellow).powi(3);

    [
        4.076_741_662_1 * long - 3.307_711_591_3 * medium + 0.230_969_929_2 * short,
        -1.268_438_004_6 * long + 2.609_757_401_1 * medium - 0.341_319_396_5 * short,
        -0.004_196_086_3 * long - 0.703_418_614_7 * medium + 1.707_614_701 * short,
    ]
}

fn linear_to_oklab([red, green, blue]: [f64; 3]) -> [f64; 3] {
    let long = (0.412_221_470_8 * red + 0.536_332_536_3 * green + 0.051_445_992_9 * blue).cbrt();
    let medium = (0.211_903_498_2 * red + 0.680_699_545_1 * green + 0.107_396_956_6 * blue).cbrt();
    let short = (0.088_302_461_9 * red + 0.281_718_837_6 * green + 0.629_978_700_5 * blue).cbrt();

    [
        0.210_454_255_3 * long + 0.793_617_785 * medium - 0.004_072_046_8 * short,
        1.977_998_495_1 * long - 2.428_592_205 * medium + 0.450_593_709_9 * short,
        0.025_904_037_1 * long + 0.782_771_766_2 * medium - 0.808_675_766 * short,
    ]
}

fn from_linear([red, green, blue]: [f64; 3], alpha: f64) -> Rgba {
    let byte = |value: f64| to_gamma(value.clamp(0.0, 1.0)) * OPAQUE;

    Rgba {
        red: byte(red),
        green: byte(green),
        blue: byte(blue),
        alpha,
    }
}

impl Rgba {
    fn linear(self) -> [f64; 3] {
        [
            to_linear(self.red / OPAQUE),
            to_linear(self.green / OPAQUE),
            to_linear(self.blue / OPAQUE),
        ]
    }

    fn oklab(self) -> [f64; 3] {
        linear_to_oklab(self.linear())
    }

    fn oklch(self) -> [f64; 3] {
        let [lightness, green_red, blue_yellow] = self.oklab();

        [
            lightness,
            green_red.hypot(blue_yellow),
            blue_yellow.atan2(green_red).to_degrees().rem_euclid(360.0),
        ]
    }

    fn hsl(self) -> [f64; 3] {
        let [red, green, blue] = [self.red, self.green, self.blue].map(|value| value / OPAQUE);
        let high = red.max(green).max(blue);
        let low = red.min(green).min(blue);
        let lightness = (high + low) / 2.0;
        let chroma = high - low;

        if chroma == 0.0 {
            return [0.0, 0.0, lightness];
        }

        let saturation = chroma / (1.0 - (2.0 * lightness - 1.0).abs());
        let sector = if high == red {
            ((green - blue) / chroma).rem_euclid(6.0)
        } else if high == green {
            (blue - red) / chroma + 2.0
        } else {
            (red - green) / chroma + 4.0
        };

        [sector * 60.0, saturation, lightness]
    }

    pub fn hex(self) -> String {
        let byte = |value: f64| value.round().clamp(0.0, OPAQUE) as u8;
        let alpha = byte(self.alpha * OPAQUE);
        let (red, green, blue) = (byte(self.red), byte(self.green), byte(self.blue));

        if alpha == u8::MAX {
            format!("#{red:02X}{green:02X}{blue:02X}")
        } else {
            format!("#{red:02X}{green:02X}{blue:02X}{alpha:02X}")
        }
    }
}

enum HueSector {
    Red,
    Yellow,
    Green,
    Cyan,
    Blue,
    Magenta,
}

impl HueSector {
    const ALL: [HueSector; 6] = [
        HueSector::Red,
        HueSector::Yellow,
        HueSector::Green,
        HueSector::Cyan,
        HueSector::Blue,
        HueSector::Magenta,
    ];

    fn of(hue: f64) -> HueSector {
        let index = (hue / 60.0) as usize;

        Self::ALL
            .into_iter()
            .nth(index)
            .unwrap_or(HueSector::Magenta)
    }
}

fn hsl_rgba(hue: f64, saturation: f64, lightness: f64, alpha: f64) -> Rgba {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let second = chroma * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());

    let (red, green, blue) = match HueSector::of(hue) {
        HueSector::Red => (chroma, second, 0.0),
        HueSector::Yellow => (second, chroma, 0.0),
        HueSector::Green => (0.0, chroma, second),
        HueSector::Cyan => (0.0, second, chroma),
        HueSector::Blue => (second, 0.0, chroma),
        HueSector::Magenta => (chroma, 0.0, second),
    };

    let offset = lightness - chroma / 2.0;
    let scale = |value: f64| (value + offset) * OPAQUE;

    Rgba {
        red: scale(red),
        green: scale(green),
        blue: scale(blue),
        alpha,
    }
}

fn oklch_rgba(lightness: f64, chroma: f64, hue: f64, alpha: f64) -> Rgba {
    let radians = hue.to_radians();

    from_linear(
        oklab_to_linear(lightness, chroma * radians.cos(), chroma * radians.sin()),
        alpha,
    )
}

fn from_rgb(inner: &str) -> Option<Rgba> {
    let (parts, opacity) = arguments(inner);
    let [red, green, blue] = parts.as_slice() else {
        return None;
    };

    Some(Rgba {
        red: channel(red, OPAQUE)?,
        green: channel(green, OPAQUE)?,
        blue: channel(blue, OPAQUE)?,
        alpha: alpha(opacity)?,
    })
}

fn from_hsl(inner: &str) -> Option<Rgba> {
    let (parts, opacity) = arguments(inner);
    let [hue_text, saturation, lightness] = parts.as_slice() else {
        return None;
    };

    Some(hsl_rgba(
        hue(hue_text)?,
        channel(saturation, 1.0)?.clamp(0.0, 1.0),
        channel(lightness, 1.0)?.clamp(0.0, 1.0),
        alpha(opacity)?,
    ))
}

fn from_oklab(inner: &str) -> Option<Rgba> {
    let (parts, opacity) = arguments(inner);
    let [lightness, green_red, blue_yellow] = parts.as_slice() else {
        return None;
    };

    Some(from_linear(
        oklab_to_linear(
            channel(lightness, 1.0)?,
            channel(green_red, OKLAB_FULL_AXIS)?,
            channel(blue_yellow, OKLAB_FULL_AXIS)?,
        ),
        alpha(opacity)?,
    ))
}

fn from_oklch(inner: &str) -> Option<Rgba> {
    let (parts, opacity) = arguments(inner);
    let [lightness, chroma, hue_text] = parts.as_slice() else {
        return None;
    };

    Some(oklch_rgba(
        channel(lightness, 1.0)?,
        channel(chroma, OKLCH_FULL_CHROMA)?.max(0.0),
        hue(hue_text)?,
        alpha(opacity)?,
    ))
}

fn from_hex(digits: &str) -> Option<Rgba> {
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }

    let full: String = match digits.len() {
        3 | 4 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
        6 | 8 => digits.to_owned(),
        _ => return None,
    };
    let pair = |index: usize| {
        full.get(index..index + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
    };

    Some(Rgba {
        red: f64::from(pair(0)?),
        green: f64::from(pair(2)?),
        blue: f64::from(pair(4)?),
        alpha: pair(6).map_or(1.0, |alpha| f64::from(alpha) / OPAQUE),
    })
}

fn space(text: &str) -> Option<Space> {
    let name = text.trim().strip_prefix("in")?.split_whitespace().next()?;

    Some(match name {
        "srgb" => Space::Srgb,
        "srgb-linear" => Space::SrgbLinear,
        "oklch" => Space::Oklch,
        "hsl" => Space::Hsl,
        _ => Space::Oklab,
    })
}

fn mixed_part(text: &str) -> Option<(Rgba, Option<f64>)> {
    let text = text.trim();
    let (colour, percent) = match text.rsplit_once(char::is_whitespace) {
        Some((colour, last)) if last.ends_with('%') => (colour, Some(channel(last, 1.0)?)),
        _ => match text.split_once(char::is_whitespace) {
            Some((first, colour)) if first.ends_with('%') => (colour, Some(channel(first, 1.0)?)),
            _ => (text, None),
        },
    };

    Some((parse_rgba(colour)?, percent))
}

fn mix_hue(from: f64, to: f64, weight: f64) -> f64 {
    let mut difference = to - from;

    if difference > 180.0 {
        difference -= 360.0;
    } else if difference < -180.0 {
        difference += 360.0;
    }

    (from + difference * weight).rem_euclid(360.0)
}

fn components(space: Space, colour: Rgba) -> [f64; 3] {
    match space {
        Space::Srgb => [colour.red, colour.green, colour.blue],
        Space::SrgbLinear => colour.linear(),
        Space::Oklab => colour.oklab(),
        Space::Oklch => colour.oklch(),
        Space::Hsl => colour.hsl(),
    }
}

fn hue_index(space: Space) -> Option<usize> {
    match space {
        Space::Oklch => Some(2),
        Space::Hsl => Some(0),
        Space::Srgb | Space::SrgbLinear | Space::Oklab => None,
    }
}

fn from_components(space: Space, [first, second, third]: [f64; 3], alpha: f64) -> Rgba {
    match space {
        Space::Srgb => Rgba {
            red: first,
            green: second,
            blue: third,
            alpha,
        },
        Space::SrgbLinear => from_linear([first, second, third], alpha),
        Space::Oklab => from_linear(oklab_to_linear(first, second, third), alpha),
        Space::Oklch => oklch_rgba(first, second, third, alpha),
        Space::Hsl => hsl_rgba(first, second, third, alpha),
    }
}

fn mix(space: Space, first: Rgba, second: Rgba, weight: f64) -> Rgba {
    let alpha = first.alpha + (second.alpha - first.alpha) * weight;
    let hue = hue_index(space);
    let (from, to) = (components(space, first), components(space, second));
    let mut mixed = [0.0; 3];

    for index in 0..3 {
        mixed[index] = if hue == Some(index) {
            mix_hue(from[index], to[index], weight)
        } else {
            let premultiplied = from[index] * first.alpha
                + (to[index] * second.alpha - from[index] * first.alpha) * weight;
            if alpha > 0.0 {
                premultiplied / alpha
            } else {
                0.0
            }
        };
    }

    from_components(space, mixed, alpha)
}

fn from_color_mix(inner: &str) -> Option<Rgba> {
    let [method, first, second] = top_level_commas(inner)[..] else {
        return None;
    };

    let (first, first_percent) = mixed_part(first)?;
    let (second, second_percent) = mixed_part(second)?;
    let (first_share, second_share) = match (first_percent, second_percent) {
        (Some(first), Some(second)) => (first, second),
        (Some(first), None) => (first, 1.0 - first),
        (None, Some(second)) => (1.0 - second, second),
        (None, None) => (0.5, 0.5),
    };
    let total = first_share + second_share;

    if total <= 0.0 {
        return None;
    }

    let mut mixed = mix(space(method)?, first, second, second_share / total);

    if total < 1.0 {
        mixed.alpha *= total;
    }

    Some(mixed)
}

fn named(name: &str) -> Option<Rgba> {
    let opaque = |red: f64, green: f64, blue: f64| Rgba {
        red,
        green,
        blue,
        alpha: 1.0,
    };

    match name {
        "white" => Some(opaque(OPAQUE, OPAQUE, OPAQUE)),
        "black" => Some(opaque(0.0, 0.0, 0.0)),
        "transparent" => Some(Rgba {
            alpha: 0.0,
            ..opaque(0.0, 0.0, 0.0)
        }),
        _ => None,
    }
}

pub fn parse_rgba(value: &str) -> Option<Rgba> {
    let lower = value.trim().to_ascii_lowercase();

    if let Some(digits) = lower.strip_prefix('#') {
        return from_hex(digits);
    }

    let Some((function, rest)) = lower.split_once('(') else {
        return named(&lower);
    };
    let inner = rest.trim_end().strip_suffix(')')?;

    match function.trim() {
        "rgb" | "rgba" => from_rgb(inner),
        "hsl" | "hsla" => from_hsl(inner),
        "oklab" => from_oklab(inner),
        "oklch" => from_oklch(inner),
        "color-mix" => from_color_mix(inner),
        _ => None,
    }
}

pub fn parse(value: &str) -> Option<String> {
    parse_rgba(value).map(Rgba::hex)
}
