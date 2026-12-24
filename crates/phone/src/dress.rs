use std::collections::HashMap;

use astral_guest::{Names, Tree};

use crate::theme::{AS_RECORDED, LIGHT, Recoloring, Role, shade};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Captured {
    pub android: bool,
    pub theme: &'static str,
}

pub const IPHONE: Captured = Captured {
    android: false,
    theme: AS_RECORDED,
};

pub const ANDROID: Captured = Captured {
    android: true,
    theme: LIGHT,
};

const IPHONE_ONLY: [&str; 12] = [
    "borderCurve",
    "pressDelay",
    "pressFeedback",
    "uiFontMetrics",
    "platformText",
    "viewMotion",
    "worklet",
    "voiceOverLeads",
    "voiceOverRank",
    "voiceOverRanks",
    "voiceOverTrails",
    "accessibilityRotors",
];
const ROW: &str = "pressDelay";
const ROW_ONLY: [&str; 4] = ["pressFeedback", "viewMotion", "worklet", "pressDelay"];
const PRESSED_ON_LIGHT: i32 = 0x1f00_0000;
const PRESSED_ON_DARK: i32 = 0x1fff_ffff;

const INSET: [&str; 6] = [
    "height",
    "minHeight",
    "padding",
    "margin",
    "paddingTop",
    "paddingBottom",
];
const INSETS: [(f64, f64); 8] = [
    (59.0, 51.81),
    (54.0, 49.0),
    (34.0, 24.0),
    (89.0, 79.0),
    (92.0, 82.0),
    (94.0, 84.0),
    (106.0, 96.0),
    (108.0, 98.0),
];

const WIDTH: [&str; 3] = ["width", "maxWidth", "minWidth"];
const WIDE: std::ops::RangeInclusive<f64> = 300.0..=393.0;
const WIDER_BY: f64 = 18.43;

fn android_width(width: f64) -> f64 {
    if WIDE.contains(&width) {
        width + WIDER_BY
    } else {
        width
    }
}

fn android_inset(size: f64) -> f64 {
    INSETS
        .iter()
        .find(|(iphone, _)| (iphone - size).abs() < 0.01)
        .map_or(size, |(_, android)| *android)
}

pub const FIRST_ASTRAL_NODE: i32 = 0x7a00_0000;
const THEME_SAMPLE: &str = "settings.appearance.theme:";
const LAUNCH_PAD: [&str; 2] = ["launch-pad", "launch-pad-frame"];
const GROUND: &str = "BACKGROUND_BASE_LOWEST";

pub struct Dress {
    android: bool,
    theme: String,
    recolorings: HashMap<&'static str, Option<Recoloring>>,
}

impl Dress {
    pub fn new(android: bool, theme: &str) -> Dress {
        Dress {
            android,
            theme: theme.to_owned(),
            recolorings: HashMap::new(),
        }
    }

    pub fn wear(&mut self, theme: &str) {
        theme.clone_into(&mut self.theme);
        self.recolorings.clear();
    }

    pub fn forget_colors(&mut self) {
        self.recolorings.clear();
    }

    fn pressed(&self) -> i32 {
        if self.theme == LIGHT {
            PRESSED_ON_LIGHT
        } else {
            PRESSED_ON_DARK
        }
    }

    fn recolor(&mut self, tree: &mut Tree, names: &Names, from: &'static str) {
        let theme = &self.theme;
        let Some(recoloring) = self
            .recolorings
            .entry(from)
            .or_insert_with(|| Recoloring::between(from, theme))
        else {
            return;
        };
        let roles: Vec<Option<Role>> = names
            .table()
            .iter()
            .map(|name| name.as_deref().and_then(Role::of))
            .collect();
        let fill = names.id("background");
        let named = names.id("accessibilityId");
        let ground = (from == AS_RECORDED)
            .then(|| shade(GROUND, &self.theme))
            .flatten();

        tree.edit((None, false), |view, (under, sample)| {
            let name = named.and_then(|named| view.text(named)).unwrap_or_default();
            let sample = *sample || name.starts_with(THEME_SAMPLE);

            if sample {
                return (None, true);
            }

            let ground = ground.filter(|_| LAUNCH_PAD.contains(&name));
            let own = fill.and_then(|fill| view.color(fill));
            view.recolor(&mut |property, color| match roles
                .get(usize::from(property))
                .copied()
                .flatten()
            {
                Some(Role::Fill) if ground.is_some() => ground.unwrap_or(color),
                Some(role) => recoloring.color(role, color, *under),
                None => color,
            });

            (own, false)
        });
    }

    fn become_android(&self, tree: &mut Tree, names: &mut Names) {
        let row = names.id(ROW);
        let row_only: Vec<u16> = ROW_ONLY.iter().filter_map(|name| names.id(name)).collect();
        let iphone_only: Vec<u16> = IPHONE_ONLY
            .iter()
            .filter(|name| !ROW_ONLY.contains(name))
            .filter_map(|name| names.id(name))
            .collect();
        let pressed = names.learn("activeBackground");
        let padding = names.learn("includeFontPadding");
        let insets: Vec<u16> = INSET.iter().filter_map(|name| names.id(name)).collect();
        let widths: Vec<u16> = WIDTH.iter().filter_map(|name| names.id(name)).collect();
        let color = self.pressed();

        tree.edit((), |view, ()| {
            for property in &widths {
                view.map_numbers(*property, android_width);
            }

            for property in &insets {
                view.map_numbers(*property, android_inset);
            }

            view.props
                .retain(|property, _| !iphone_only.contains(property));

            if view.kind == b"text"
                && let Some(padding) = padding
            {
                view.set_flag(padding, true);
            }

            if row.is_some_and(|row| view.props.contains_key(&row)) {
                view.props
                    .retain(|property, _| !row_only.contains(property));

                if let Some(pressed) = pressed {
                    view.set_int(pressed, color);
                }
            }
        });
    }

    fn press_as_shown(&self, tree: &mut Tree, names: &Names) {
        let Some(pressed) = names.id("activeBackground") else {
            return;
        };
        let color = self.pressed();

        tree.edit((), |view, ()| {
            if view.props.contains_key(&pressed) {
                view.set_int(pressed, color);
            }
        });
    }

    pub fn apply(&mut self, tree: &mut Tree, names: &mut Names, captured: Captured) {
        tree.keep(|id| id < FIRST_ASTRAL_NODE);
        self.recolor(tree, names, captured.theme);

        if captured.android {
            self.press_as_shown(tree, names);
        } else if self.android {
            self.become_android(tree, names);
        }
    }
}
