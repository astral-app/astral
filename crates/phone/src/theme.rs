use std::collections::HashMap;
use std::sync::OnceLock;

const TOKENS: &str = include_str!("../../../docs/themes/palettes/phoenix-tokens.toml");
pub const DARK: &str = "dark";
pub const LIGHT: &str = "light";
pub const AS_RECORDED: &str = "recorded";
const THEMES: [&str; 4] = ["ash", DARK, LIGHT, "onyx"];
const SWITCH_OFF: &str = "SWITCH_BACKGROUND_DEFAULT";
const SWITCH_THUMB: &str = "SWITCH_THUMB_BACKGROUND_DEFAULT";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Fill,
    Line,
    Text,
    Icon,
    Fade,
}

struct Token {
    name: &'static str,
    colors: [u32; THEMES.len()],
}

const VEIL: u32 = 0x8f00_0000;
const VEIL_OF: &str = "BACKGROUND_BASE_LOWEST";
const FADES: [&str; 3] = [
    "BACKGROUND_BASE_LOWEST",
    "BACKGROUND_BASE_LOW",
    "BACKGROUND_SURFACE_HIGH",
];
const ALPHA: u32 = 0xff00_0000;
const RECORDED: [(Role, u32, &str); 30] = [
    (Role::Fade, 0xb300_0000, "BACKGROUND_BASE_LOWEST"),
    (Role::Fade, 0x0000_0000, "BACKGROUND_BASE_LOWEST"),
    (Role::Fill, 0xff0d_2b53, "BACKGROUND_BASE_LOWEST"),
    (Role::Fill, 0xff27_0d53, "BACKGROUND_BASE_LOWEST"),
    (Role::Fill, 0xff0a_3741, "BACKGROUND_BASE_LOWEST"),
    (Role::Fill, 0xff27_0056, "BACKGROUND_BASE_LOWEST"),
    (Role::Fill, 0xff27_84ff, "BACKGROUND_BASE_LOW"),
    (Role::Fill, 0xff78_29ff, "BACKGROUND_BASE_LOW"),
    (Role::Fill, 0xff04_1b2e, "BACKGROUND_BASE_LOW"),
    (Role::Fill, 0xff19_042e, "BACKGROUND_BASE_LOW"),
    (Role::Fill, 0xff18_042c, "BACKGROUND_BASE_LOW"),
    (Role::Fill, 0xb300_0000, "BACKGROUND_BASE_LOW"),
    (Role::Fill, 0x3300_0000, "BACKGROUND_BASE_LOW"),
    (Role::Fill, 0xff0c_0e27, "BACKGROUND_SURFACE_HIGH"),
    (Role::Fill, 0xff16_1727, "BACKGROUND_SURFACE_HIGH"),
    (Role::Fill, 0xff39_1862, "BACKGROUND_SURFACE_HIGH"),
    (
        Role::Fill,
        0xff07_2c4b,
        "MOBILE_CHATINPUT_BACKGROUND_DEFAULT",
    ),
    (Role::Fill, 0xff1a_424c, "INTERACTIVE_BACKGROUND_DEFAULT"),
    (Role::Fill, 0xff00_5e74, "INTERACTIVE_BACKGROUND_DEFAULT"),
    (Role::Fill, 0x0dd6_edff, "BACKGROUND_MOD_MUTED"),
    (Role::Fill, 0x1ad6_edff, "BACKGROUND_MOD_SUBTLE"),
    (Role::Fill, 0x1fd6_edff, "BACKGROUND_MOD_SUBTLE"),
    (Role::Fill, 0x1aff_ffff, "BACKGROUND_MOD_SUBTLE"),
    (Role::Line, 0x00ff_ffff, "BORDER_MUTED"),
    (Role::Line, 0xff00_5e74, "BORDER_MUTED"),
    (Role::Text, 0xf5ff_ffff, "TEXT_DEFAULT"),
    (Role::Text, 0xe0ff_ffff, "TEXT_SUBTLE"),
    (Role::Text, 0xc2ff_ffff, "TEXT_MUTED"),
    (Role::Icon, 0xf5ff_ffff, "ICON_DEFAULT"),
    (Role::Icon, 0xe0ff_ffff, "ICON_SUBTLE"),
];

const CHOSEN: [(Role, &str); 12] = [
    (Role::Fill, "BACKGROUND_SURFACE_HIGH"),
    (Role::Fill, "BORDER_SUBTLE"),
    (Role::Fill, "INTERACTIVE_BACKGROUND_DEFAULT"),
    (Role::Fill, "INTERACTIVE_BACKGROUND_SELECTED"),
    (Role::Fill, SWITCH_OFF),
    (Role::Line, "BORDER_SUBTLE"),
    (Role::Line, "BORDER_MUTED"),
    (Role::Line, "SWITCH_BORDER_DEFAULT"),
    (Role::Line, "RADIO_BORDER_DEFAULT"),
    (Role::Line, "BORDER_STRONG"),
    (Role::Text, "WHITE"),
    (Role::Icon, "WHITE"),
];

impl Role {
    pub fn of(property: &str) -> Option<Role> {
        Some(match property {
            "background" | "bg" | "maxTrackTint" | "loadingBackground" => Role::Fill,
            "borderColor" => Role::Line,
            "color" | "placeholderColor" => Role::Text,
            "tint" => Role::Icon,
            "backgroundGradient" | "colors" => Role::Fade,
            _ => return None,
        })
    }

    fn families(self) -> &'static [&'static str] {
        match self {
            Role::Fill | Role::Fade => &[
                "BACKGROUND",
                "CARD",
                "CHAT",
                "CONTROL",
                "BUTTON",
                "BADGE",
                "INPUT",
                "MOBILE",
                "SLIDER",
                "STATUS",
            ],
            Role::Line => &["BORDER", "APP_FRAME", "CONTROL", "INPUT", "CARD"],
            Role::Text => &[
                "TEXT",
                "INTERACTIVE",
                "CONTROL",
                "CHANNEL",
                "INPUT",
                "MENTION",
            ],
            Role::Icon => &["ICON", "INTERACTIVE", "TEXT", "CONTROL", "CHANNEL"],
        }
    }
}

fn argb(css: &str) -> Option<u32> {
    let rgba = u32::from_str_radix(css.strip_prefix('#')?, 16).ok()?;
    Some(rgba.rotate_right(8))
}

fn quoted(line: &'static str, key: &str) -> Option<&'static str> {
    line.strip_prefix(key)?
        .strip_prefix(" = \"")?
        .strip_suffix('"')
}

fn read_tokens() -> Vec<Token> {
    TOKENS
        .split("[colors.")
        .skip(1)
        .filter_map(|section| {
            let (name, values) = section.split_once(']')?;
            let mut colors = [0; THEMES.len()];

            for (color, theme) in colors.iter_mut().zip(THEMES) {
                *color = values
                    .lines()
                    .find_map(|line| quoted(line, theme))
                    .and_then(argb)?;
            }

            Some(Token { name, colors })
        })
        .collect()
}

fn tokens() -> &'static [Token] {
    static READ: OnceLock<Vec<Token>> = OnceLock::new();
    READ.get_or_init(read_tokens)
}

fn token(name: &str, theme: usize) -> Option<u32> {
    tokens()
        .iter()
        .find(|token| token.name == name)
        .map(|token| token.colors[theme])
}

pub fn shade(name: &str, theme: &str) -> Option<u32> {
    let theme = THEMES.iter().position(|known| *known == theme)?;
    token(name, theme)
}

pub struct Recoloring {
    recorded: bool,
    from: usize,
    to: usize,
    known: HashMap<(Role, u32), u32>,
}

impl Recoloring {
    pub fn between(from: &str, to: &str) -> Option<Recoloring> {
        if from == to {
            return None;
        }

        let place = |wanted: &str| THEMES.iter().position(|theme| *theme == wanted);
        let dark = place(DARK)?;

        Some(Recoloring {
            recorded: from == AS_RECORDED,
            from: place(from).unwrap_or(dark),
            to: place(to).unwrap_or(dark),
            known: HashMap::new(),
        })
    }

    fn behind_gradient(&self, role: Role, color: u32) -> Option<u32> {
        if !self.recorded {
            return None;
        }

        let place = if role == Role::Fade { Role::Fill } else { role };
        let named = |wanted: Role, seen: &dyn Fn(u32) -> bool| {
            RECORDED
                .iter()
                .find(|(named, known, _)| *named == wanted && seen(*known))
                .and_then(|(_, _, name)| token(name, self.to))
        };

        if role == Role::Fade && color == 0 {
            return named(role, &|known| known == 0).map(|shown| shown & !ALPHA);
        }

        if place == Role::Fill && color == VEIL {
            return token(VEIL_OF, self.to).map(|shown| shown & !ALPHA | VEIL);
        }

        named(role, &|known| known == color)
            .or_else(|| named(place, &|known| known == color))
            .or_else(|| {
                (role == Role::Fade && color & ALPHA == 0)
                    .then(|| named(place, &|known| known & !ALPHA == color))?
                    .map(|shown| shown & !ALPHA)
            })
    }

    fn chosen(&self, role: Role, color: u32) -> Option<u32> {
        CHOSEN
            .iter()
            .filter(|(named, _)| *named == role)
            .find(|(_, name)| token(name, self.from) == Some(color))
            .and_then(|(_, name)| token(name, self.to))
    }

    fn faded(&self, color: u32) -> Option<u32> {
        FADES
            .iter()
            .find(|name| {
                token(name, self.from)
                    .is_some_and(|known| known == color || known & !ALPHA == color)
            })
            .and_then(|name| token(name, self.to))
            .map(|shown| shown & (color | !ALPHA))
    }

    fn commonest(&self, role: Role, color: u32) -> Option<u32> {
        if self.from == self.to {
            return None;
        }

        if role == Role::Fade {
            return self.faded(color);
        }

        let matching: Vec<&Token> = tokens()
            .iter()
            .filter(|token| token.colors[self.from] == color)
            .collect();
        let related: Vec<&Token> = matching
            .iter()
            .copied()
            .filter(|token| {
                role.families()
                    .iter()
                    .any(|family| token.name.starts_with(family))
            })
            .collect();
        let voters = if related.is_empty() {
            matching
        } else {
            related
        };
        let votes = |color: u32| {
            voters
                .iter()
                .filter(|token| token.colors[self.to] == color)
                .count()
        };

        voters
            .iter()
            .rev()
            .map(|token| token.colors[self.to])
            .max_by_key(|color| votes(*color))
    }

    pub fn color(&mut self, role: Role, color: u32, under: Option<u32>) -> u32 {
        let switch = under.is_some() && under == token(SWITCH_OFF, self.from);

        if switch
            && role == Role::Fill
            && token(SWITCH_THUMB, self.from) == Some(color)
            && let Some(thumb) = token(SWITCH_THUMB, self.to)
        {
            return thumb;
        }

        if let Some(known) = self.known.get(&(role, color)) {
            return *known;
        }

        let changed = self
            .behind_gradient(role, color)
            .or_else(|| self.chosen(role, color))
            .or_else(|| self.commonest(role, color))
            .unwrap_or(color);
        self.known.insert((role, color), changed);
        changed
    }
}
