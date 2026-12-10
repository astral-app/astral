//! The top of a plugin's page, after Unbound's addon page header: a large icon tile beside the name and version
//! tag, then the authors and the description.

use super::super::clone::{Change, Edit};
use super::{Builder, Card, Role, TRANSLUCENT_FILL};

const TILE_SIZE: f64 = 64.0;
const TILE_RADIUS: f64 = 18.0;
const GLYPH_SIZE: f64 = 32.0;
const NAME_SIZE: f64 = 24.0;
const DESCRIPTION_SIZE: f64 = 16.0;

impl Builder<'_> {
    /// Text in Discord's own row-title typography, resized for the header.
    fn header_text(
        &mut self,
        text: &[u8],
        size: f64,
        line_height: f64,
        weight: i32,
        lines: i32,
    ) -> i32 {
        let properties = self.properties;
        self.clone_role(
            Role::RowTitle,
            &[
                Change::text(properties.text, text),
                Change::number(properties.font_size, size),
                Change::number(properties.line_height, line_height),
                Change {
                    property: properties.font_weight,
                    edit: Edit::Integer(weight),
                },
                Change {
                    property: properties.max_lines,
                    edit: if lines > 0 {
                        Edit::Integer(lines)
                    } else {
                        Edit::Drop
                    },
                },
                Change::drop(properties.flex),
            ],
        )
    }

    fn header_tile(&mut self, icon: Option<&[u8]>) -> i32 {
        let properties = self.properties;
        let glyph = self.icon(icon.unwrap_or(b"res://astral_plug"), GLYPH_SIZE);
        let tile = self.node(b"view", 7);
        self.out.prop_string(properties.align, b"center");
        self.out.prop_string(properties.justify, b"center");
        self.long(properties.background, TRANSLUCENT_FILL);
        self.out.prop_number(properties.width, TILE_SIZE);
        self.out.prop_number(properties.height, TILE_SIZE);
        self.out.prop_number(properties.radius, TILE_RADIUS);
        self.out.prop_number(properties.shrink, 0.0);
        self.children(tile, &[glyph]);
        tile
    }

    pub(super) fn plugin_header(&mut self, header: &Card) -> i32 {
        let properties = self.properties;
        let tile = self.header_tile(header.icon.as_deref());
        let mut title_children = vec![self.header_text(&header.title, NAME_SIZE, 30.0, 700, 2)];

        if !header.version.is_empty() {
            let tag = self.version_tag(&header.version);
            let meta = self.node(b"view", 2);
            self.out.prop_string(properties.direction, b"row");
            self.out.prop_string(properties.align, b"center");
            self.children(meta, &[tag]);
            title_children.push(meta);
        }

        let titles = self.node(b"view", 4);
        self.out.prop_string(properties.direction, b"column");
        self.out.prop_number(properties.flex, 1.0);
        self.out.prop_number(properties.min_width, 0.0);
        self.out.prop_number(properties.gap, 4.0);
        self.children(titles, &title_children);
        let identity = self.node(b"view", 4);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_string(properties.align, b"center");
        self.out.prop_number(properties.gap, 14.0);
        self.out.prop_string(properties.width, b"fill");
        self.children(identity, &[tile, titles]);
        let mut children = vec![identity];

        if !header.authors.is_empty() {
            children.push(self.authors(header));
        }

        if !header.description.is_empty() {
            children.push(self.header_text(&header.description, DESCRIPTION_SIZE, 22.0, 400, 0));
        }

        let column = self.node(b"view", 4);
        self.out.prop_string(properties.direction, b"column");
        self.out.prop_number(properties.gap, 14.0);
        self.out
            .prop_quad(properties.padding, [0.0, 12.0, 0.0, 8.0]);
        self.out.prop_string(properties.width, b"fill");
        self.children(column, &children);
        column
    }
}
