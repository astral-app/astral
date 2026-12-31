/// A colour as packs write it: `#RRGGBB`, or `#AARRGGBB` when it lets something through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Color {
    alpha: u8,
    red: u8,
    green: u8,
    blue: u8,
}

impl Color {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#').unwrap_or(text);
        let value = u32::from_str_radix(digits, 16).ok()?;

        let value = match digits.len() {
            6 => 0xFF00_0000 | value,
            8 => value,
            _ => return None,
        };

        let [alpha, red, green, blue] = value.to_be_bytes();

        Some(Self {
            alpha,
            red,
            green,
            blue,
        })
    }

    pub(crate) fn channels(self) -> [f32; 4] {
        [self.red, self.green, self.blue, self.alpha].map(|channel| f32::from(channel) / 255.0)
    }
}
