//! The parts of an addon card on the Plugins, Design and Marketplace pages, after Unbound's `AddonCard`,
//! `AddonTitle`, `AddonTag` and `AddonAuthors`. `Builder::card` in pages.rs lays them out.

use super::{
    BRAND_TEXT, Builder, CRITICAL_TEXT, Card, DESTRUCTIVE_FILL, Role, SUBTLE_BORDER,
    TRANSLUCENT_FILL, TagVariant, style,
};

pub(super) const TILE_SIZE: f64 = 40.0;
const TITLE_LINE: f64 = 20.0;
const AUTHORS_LINE: f64 = 18.0;

/// The gap that makes the title and authors lines together exactly as tall as the icon tile.
pub(super) const HEADING_GAP: f64 = TILE_SIZE - TITLE_LINE - AUTHORS_LINE;

const AVATAR_SIZE: f64 = 18.0;
const PREVIEW_HEIGHT: f64 = 130.0;
const PREVIEW_RADIUS: f64 = 12.0;
const PREVIEW_MARGIN: f32 = 6.0;

/// Unbound dims a failed addon's whole card.
pub(super) const FAILED_OPACITY: f64 = 0.5;

/// The card's gap, then this, put the error 18pt below the description as in Unbound.
const ERROR_MARGIN: f32 = 12.0;

/// The row colour the card falls back to when no Discord template carries one.
const CARD_FILL: u32 = 0x1497_979F;

impl Builder<'_> {
    /// Unbound's `AddonTag`: a small pill holding a version or a label such as Library.
    pub(super) fn addon_tag(&mut self, text: &[u8], variant: TagVariant) -> i32 {
        let properties = self.properties;
        let tag = self.node(b"view", 4);
        self.long(
            properties.background,
            if variant == TagVariant::New {
                DESTRUCTIVE_FILL
            } else {
                TRANSLUCENT_FILL
            },
        );
        self.out.prop_quad(properties.padding, [6.0, 2.0, 6.0, 2.0]);
        self.out.prop_number(properties.radius, 6.0);
        self.out.prop_number(properties.shrink, 0.0);

        let label = match variant {
            TagVariant::Muted => self.text(text, style(10.0, 600, 0.62, 1, false)),
            TagVariant::Brand => {
                self.colored_text(text, style(10.0, 600, 1.0, 1, false), BRAND_TEXT)
            }
            TagVariant::New => {
                self.colored_text(text, style(10.0, 700, 1.0, 1, false), 0xFFFF_FFFF)
            }
        };

        self.children(tag, &[label]);
        tag
    }

    pub(super) fn version_tag(&mut self, text: &[u8]) -> i32 {
        self.addon_tag(text, TagVariant::Muted)
    }

    pub(super) fn card_preview(&mut self, source: &[u8]) -> i32 {
        let properties = self.properties;
        let preview = self.node(b"image", 7);
        self.out.prop_string(properties.uri, source);
        self.out.prop_string(properties.width, b"fill");
        self.out.prop_number(properties.height, PREVIEW_HEIGHT);
        self.out.prop_number(properties.radius, PREVIEW_RADIUS);
        self.out.prop_string(properties.scale, b"fill");
        self.long(properties.background, TRANSLUCENT_FILL);
        self.out
            .prop_quad(properties.margin, [0.0, PREVIEW_MARGIN, 0.0, 0.0]);
        preview
    }

    fn avatar(&mut self, source: &[u8], first: bool) -> i32 {
        let properties = self.properties;
        let avatar = self.node(b"image", 7);
        self.out.prop_string(properties.uri, source);
        self.out.prop_number(properties.width, AVATAR_SIZE);
        self.out.prop_number(properties.height, AVATAR_SIZE);
        self.out.prop_number(properties.radius, AVATAR_SIZE / 2.0);
        self.out.prop_string(properties.scale, b"fill");
        self.out.prop_quad(
            properties.margin,
            [if first { 0.0 } else { -5.0 }, 0.0, 0.0, 0.0],
        );
        self.out.prop_number(properties.shrink, 0.0);
        avatar
    }

    pub(super) fn authors(&mut self, card: &Card) -> i32 {
        let properties = self.properties;
        let mut children = Vec::new();

        if !card.avatars.is_empty() {
            let avatars: Vec<i32> = card
                .avatars
                .iter()
                .enumerate()
                .map(|(index, avatar)| self.avatar(avatar, index == 0))
                .collect();
            let pile = self.node(b"view", 3);
            self.out.prop_string(properties.direction, b"row");
            self.out.prop_string(properties.align, b"center");
            self.out.prop_number(properties.shrink, 0.0);
            self.children(pile, &avatars);
            children.push(pile);
        }

        children.push(self.text(&card.authors, style(12.0, 500, 0.62, 1, false).shrinking()));
        let row = self.node(b"view", 4);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_string(properties.align, b"center");
        self.out.prop_number(properties.gap, 5.0);
        self.out.prop_number(properties.height, AUTHORS_LINE);
        self.children(row, &children);
        row
    }

    /// Unbound's `AddonTitle`: the name on one line, then its tag, kept to the title's 20pt line.
    pub(super) fn card_title(&mut self, card: &Card) -> i32 {
        let properties = self.properties;
        let name = self.text(&card.title, style(16.0, 600, 1.0, 1, false).shrinking());

        if card.tag.is_empty() {
            return name;
        }

        let tag = self.addon_tag(&card.tag, card.tag_variant);
        let row = self.node(b"view", 4);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_string(properties.align, b"center");
        self.out.prop_number(properties.gap, 8.0);
        self.out.prop_number(properties.height, TITLE_LINE);
        self.children(row, &[name, tag]);
        row
    }

    /// The development-copy badge, then the version, as Unbound's card ends its description line.
    pub(super) fn card_tags(&mut self, card: &Card) -> Option<i32> {
        let properties = self.properties;
        let mut tags = Vec::new();

        if !card.badge.is_empty() {
            tags.push(self.addon_tag(&card.badge, TagVariant::Brand));
        }

        if !card.version.is_empty() {
            tags.push(self.version_tag(&card.version));
        }

        if tags.len() < 2 {
            return tags.pop();
        }

        let row = self.node(b"view", 3);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_number(properties.gap, 6.0);
        self.out.prop_number(properties.shrink, 0.0);
        self.children(row, &tags);
        Some(row)
    }

    /// A failed or conflicting addon's error, in Discord's critical text colour.
    pub(super) fn card_error(&mut self, text: &[u8]) -> i32 {
        let properties = self.properties;
        let error = self.colored_text(text, style(12.0, 500, 1.0, 3, false), CRITICAL_TEXT);
        let wrap = self.node(b"view", 1);
        self.out
            .prop_quad(properties.margin, [0.0, ERROR_MARGIN, 0.0, 0.0]);
        self.children(wrap, &[error]);
        wrap
    }

    /// The fill and border of Discord's own settings card, falling back to its row's fill.
    pub(super) fn card_surface(&self) -> (u32, u32) {
        let properties = self.properties;
        let row = self.template_color(Role::Row, properties.background, CARD_FILL);
        let card = self.template_color(Role::Card, properties.background, 0);
        let background = if card >> 24 == 0 { row } else { card };
        (
            background,
            self.template_color(Role::Card, properties.border_color, SUBTLE_BORDER),
        )
    }
}
