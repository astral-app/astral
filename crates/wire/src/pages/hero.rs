//! The top of a settings page, after Unbound's: a centred logo over an optional title and caption, and a
//! row of quick-action tiles cloned from Discord's own settings row, so they look and press like one.

use super::{
    AstralPageSpec, Builder, CRITICAL_TEXT, Change, Edit, LOGO_ICON, Role, SUBTLE_BORDER,
    SWITCH_ON, generational, list, style, text, text_or_empty,
};

const LOGO_SIZE: f64 = 84.0;
const BADGE_SIZE: f64 = 60.0;
pub(super) const POSITIVE: u32 = 0xFF23_A55A;
pub(super) const WARNING: u32 = 0xFFF0_B232;
const ON_BRAND: u32 = 0xFFFF_FFFF;

/// The alpha byte of a feedback badge's fill: its tone's colour at about 16%, like Discord's feedback backgrounds.
const FEEDBACK_ALPHA: u32 = 0x2900_0000;

const TILE_ICON_SIZE: f64 = 24.0;
const TILE_RADIUS: f64 = 16.0;
const TILE_PADDING: [f32; 4] = [4.0, 14.0, 4.0, 14.0];
const TILE_TEXT_SIZE: f64 = 13.0;
const MAX_TILES: usize = 4;

#[derive(Hash)]
pub(super) struct Hero {
    title: Vec<u8>,
    caption: Vec<u8>,
    icon: Vec<u8>,
    tone: Vec<u8>,
}

/// A badge's circle fill and, unless it keeps Discord's own icon tint, its glyph's tint, after Unbound's
/// hero badge: brand on Discord's blurple, feedback tones on a faint wash of their colour, neutral on the subtle
/// fill Discord uses for secondary surfaces.
fn tone_colors(tone: &[u8], shade: impl Fn(u32) -> u32) -> (u32, Option<u32>) {
    let feedback = |color: u32| {
        let color = shade(color);
        ((color & 0x00FF_FFFF) | FEEDBACK_ALPHA, Some(color))
    };

    match tone {
        b"brand" => (SWITCH_ON, Some(ON_BRAND)),
        b"positive" => feedback(POSITIVE),
        b"warning" => feedback(WARNING),
        b"critical" => feedback(CRITICAL_TEXT),
        _ => (SUBTLE_BORDER, None),
    }
}

#[derive(Hash)]
pub(super) struct Tile {
    key: Vec<u8>,
    title: Vec<u8>,
    icon: Vec<u8>,
}

pub(super) fn hero_of(spec: &AstralPageSpec) -> Option<Hero> {
    text(spec.hero_title).map(|title| Hero {
        title,
        caption: text_or_empty(spec.hero_caption),
        icon: text_or_empty(spec.hero_icon),
        tone: text_or_empty(spec.hero_tone),
    })
}

pub(super) fn tiles_of(spec: &AstralPageSpec) -> Vec<Tile> {
    list(spec.tiles, spec.tile_count)
        .iter()
        .take(MAX_TILES)
        .map(|tile| Tile {
            key: text_or_empty(tile.key),
            title: text_or_empty(tile.title),
            icon: text_or_empty(tile.icon),
        })
        .filter(|tile| !tile.key.is_empty())
        .collect()
}

impl Builder<'_> {
    /// A status glyph centred in a filled circle, its glyph half the circle's size.
    pub(super) fn badge(&mut self, icon: &[u8], size: f64, fill: u32) -> i32 {
        self.tinted_badge(icon, size, fill, None)
    }

    /// A badge whose glyph takes `tint` in place of Discord's icon colour.
    fn tinted_badge(&mut self, icon: &[u8], size: f64, fill: u32, tint: Option<u32>) -> i32 {
        let properties = self.properties;

        let glyph = match tint {
            Some(tint) => self.clone_role(
                Role::RowIcon,
                &[
                    Change::text(properties.uri, &generational(icon)),
                    Change::number(properties.width, size / 2.0),
                    Change::number(properties.height, size / 2.0),
                    Change::drop(properties.margin),
                    Change {
                        property: properties.tint,
                        edit: Edit::Integer(tint as i32),
                    },
                ],
            ),
            None => self.icon(icon, size / 2.0),
        };

        let circle = self.node(b"view", 6);
        self.out.prop_string(properties.align, b"center");
        self.out.prop_string(properties.justify, b"center");
        self.long(properties.background, fill);
        self.out.prop_number(properties.width, size);
        self.out.prop_number(properties.height, size);
        self.out.prop_number(properties.radius, size / 2.0);
        self.children(circle, &[glyph]);
        circle
    }

    pub(super) fn hero(&mut self, hero: &Hero) -> i32 {
        let properties = self.properties;
        let branded = hero.icon.is_empty();

        let logo = if branded {
            self.logo()
        } else {
            let (fill, tint) = tone_colors(&hero.tone, |color| self.shade(color));
            self.tinted_badge(&hero.icon, BADGE_SIZE, fill, tint)
        };

        let mut lines = Vec::new();

        if !hero.title.is_empty() {
            lines.push(self.text(&hero.title, style(20.0, 700, 1.0, 1, false)));
        }

        if !hero.caption.is_empty() {
            lines.push(self.text(&hero.caption, style(14.0, 500, 0.62, 2, false)));
        }

        let mut children = vec![logo];

        if !lines.is_empty() {
            let block = self.node(b"view", 3);
            self.out.prop_string(properties.direction, b"column");
            self.out.prop_string(properties.align, b"center");
            self.out.prop_number(properties.gap, 4.0);
            self.children(block, &lines);
            children.push(block);
        }

        let column = self.node(b"view", 5);
        self.out.prop_string(properties.direction, b"column");
        self.out.prop_string(properties.align, b"center");
        self.out
            .prop_number(properties.gap, if branded { 16.0 } else { 14.0 });

        let padding = if branded {
            [0.0, 24.0, 0.0, 16.0]
        } else {
            [0.0, 20.0, 0.0, 4.0]
        };

        self.out.prop_quad(properties.padding, padding);
        self.out.prop_string(properties.width, b"fill");
        self.children(column, &children);
        column
    }

    fn logo(&mut self) -> i32 {
        let properties = self.properties;
        self.clone_role(
            Role::RowIcon,
            &[
                Change::text(properties.uri, &generational(LOGO_ICON)),
                Change::number(properties.width, LOGO_SIZE),
                Change::number(properties.height, LOGO_SIZE),
                Change::drop(properties.margin),
                Change::drop(properties.tint),
            ],
        )
    }

    fn tile(&mut self, tile: &Tile) -> i32 {
        let properties = self.properties;
        let identifier = [b"astral.row.".as_slice(), &tile.key].concat();
        // Discord's own settings row supplies the card fill and press feedback; only its shape changes.
        let node = self.clone_role(
            Role::Row,
            &[
                Change::text(properties.accessibility_id, &identifier),
                Change::text(properties.accessibility_label, &tile.title),
                Change::text(properties.role, b"button"),
                Change::number(properties.radius, TILE_RADIUS),
                Change::drop(properties.radius_top_left),
                Change::drop(properties.radius_top_right),
                Change::drop(properties.radius_bottom_left),
                Change::drop(properties.radius_bottom_right),
                Change {
                    property: properties.border_color,
                    edit: Edit::Integer(self.shade(SUBTLE_BORDER) as i32),
                },
                Change::number(properties.border_width, 1.0),
                Change::drop(properties.padding),
                Change::drop(properties.margin),
                Change::drop(properties.height),
                Change::drop(properties.width),
                Change::number(properties.flex, 1.0),
                Change::number(properties.min_width, 0.0),
            ],
        );
        let glyph = self.icon(&tile.icon, TILE_ICON_SIZE);
        let label = self.text(&tile.title, style(TILE_TEXT_SIZE, 600, 1.0, 1, false));
        let content = self.node(b"view", 6);
        self.out.prop_string(properties.direction, b"column");
        self.out.prop_string(properties.align, b"center");
        self.out.prop_string(properties.justify, b"center");
        self.out.prop_number(properties.gap, 10.0);
        self.out.prop_quad(properties.padding, TILE_PADDING);
        self.out.prop_number(properties.flex, 1.0);
        self.children(content, &[glyph, label]);
        self.children(node, &[content]);
        node
    }

    pub(super) fn tiles(&mut self, tiles: &[Tile]) -> i32 {
        let properties = self.properties;
        let children: Vec<i32> = tiles.iter().map(|tile| self.tile(tile)).collect();
        let row = self.node(b"view", 4);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_number(properties.gap, 8.0);
        self.out.prop_string(properties.width, b"fill");
        self.out.prop_quad(properties.margin, [0.0, 4.0, 0.0, 8.0]);
        self.children(row, &children);
        row
    }
}
