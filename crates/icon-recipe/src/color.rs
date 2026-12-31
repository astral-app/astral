use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A colour as packs write it: `#RRGGBB`, or `#AARRGGBB` when it lets something through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub alpha: u8,
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl Color {
    pub fn parse(text: &str) -> Option<Self> {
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

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;

        Color::parse(&text).ok_or_else(|| {
            serde::de::Error::custom(format!("'{text}' is not a color like #8B5CF6"))
        })
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Self {
            alpha,
            red,
            green,
            blue,
        } = self;

        if *alpha == u8::MAX {
            serializer.serialize_str(&format!("#{red:02X}{green:02X}{blue:02X}"))
        } else {
            serializer.serialize_str(&format!("#{alpha:02X}{red:02X}{green:02X}{blue:02X}"))
        }
    }
}
