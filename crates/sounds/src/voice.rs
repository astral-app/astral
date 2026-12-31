use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum Voice {
    Soft,
    Bell,
    Wood,
    Glass,
    Retro,
}

#[derive(Clone, Copy)]
pub struct Partial {
    pub ratio: f32,
    pub level: f32,
    pub ring: f32,
}

const fn partial(ratio: f32, level: f32, ring: f32) -> Partial {
    Partial { ratio, level, ring }
}

const SOFT: &[Partial] = &[
    partial(1.0, 1.0, 1.0),
    partial(2.0, 0.35, 0.7),
    partial(3.0, 0.18, 0.5),
    partial(4.0, 0.1, 0.35),
];

const BELL: &[Partial] = &[
    partial(1.0, 1.0, 1.0),
    partial(2.0, 0.7, 0.8),
    partial(3.0, 0.45, 0.55),
    partial(4.2, 0.35, 0.4),
    partial(5.4, 0.25, 0.3),
    partial(6.8, 0.15, 0.2),
];

const WOOD: &[Partial] = &[
    partial(1.0, 1.0, 0.5),
    partial(3.93, 0.4, 0.16),
    partial(9.24, 0.2, 0.06),
];

const GLASS: &[Partial] = &[
    partial(1.0, 1.0, 1.0),
    partial(2.32, 0.5, 0.65),
    partial(4.25, 0.35, 0.35),
    partial(6.63, 0.2, 0.2),
];

const RETRO: &[Partial] = &[
    partial(1.0, 1.0, 0.7),
    partial(3.0, 0.33, 0.7),
    partial(5.0, 0.2, 0.7),
    partial(7.0, 0.14, 0.7),
    partial(9.0, 0.11, 0.7),
    partial(11.0, 0.09, 0.7),
];

impl Voice {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "soft" => Self::Soft,
            "bell" => Self::Bell,
            "wood" => Self::Wood,
            "glass" => Self::Glass,
            "retro" => Self::Retro,
            _ => return None,
        })
    }

    pub fn partials(self) -> &'static [Partial] {
        match self {
            Self::Soft => SOFT,
            Self::Bell => BELL,
            Self::Wood => WOOD,
            Self::Glass => GLASS,
            Self::Retro => RETRO,
        }
    }
}
