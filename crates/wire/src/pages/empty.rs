//! What a card page shows when it has no cards, after Unbound's empty states: a badge, an optional title, a
//! muted line and an optional button, centred in the space under the toolbar.

use super::buttons::{Size, Variant};
use super::{AstralPageSpec, Builder, Role, SWITCH_ON, TRANSLUCENT_FILL, text, text_or_empty};

const BADGE_SIZE: f64 = 60.0;

#[derive(Debug)]
pub(super) struct Empty {
    icon: Vec<u8>,
    title: Vec<u8>,
    body: Vec<u8>,
    button: Option<(Vec<u8>, Vec<u8>)>,
    brand: bool,
}

pub(super) fn empty_of(spec: &AstralPageSpec) -> Option<Empty> {
    text(spec.empty_body).map(|body| Empty {
        icon: text(spec.empty_icon).unwrap_or_else(|| b"res://ic_mana_magnifying_glass".to_vec()),
        title: text_or_empty(spec.empty_title),
        body,
        button: text(spec.empty_button_key).zip(text(spec.empty_button_title)),
        brand: spec.empty_brand != 0,
    })
}

impl Builder<'_> {
    /// A line of text in the row title's colour, its wrapped lines centred like Unbound's `textAlign: 'center'`.
    fn centred_text(
        &mut self,
        text: &[u8],
        size: f64,
        weight: i32,
        opacity: f64,
        lines: i32,
    ) -> i32 {
        let properties = self.properties;
        let color = self.template_color(Role::RowTitle, properties.color, 0xFFFB_FBFB);
        let node = self.node(b"text", 8);
        self.out.prop_string(properties.text, text);
        self.long(properties.color, color);
        self.out.prop_number(properties.font_size, size);
        self.out.prop_int(properties.font_weight, weight);
        self.out.prop_number(properties.line_height, size + 4.0);
        self.out.prop_number(properties.opacity, opacity);
        self.out.prop_int(properties.max_lines, lines);
        self.out.prop_string(properties.text_align, b"center");
        node
    }

    pub(super) fn empty_state(&mut self, empty: &Empty) -> i32 {
        let properties = self.properties;
        let badge = self.badge(
            &empty.icon,
            BADGE_SIZE,
            if empty.brand {
                SWITCH_ON
            } else {
                TRANSLUCENT_FILL
            },
        );
        let mut lines = Vec::new();

        if !empty.title.is_empty() {
            lines.push(self.centred_text(&empty.title, 20.0, 700, 1.0, 2));
        }

        let body_size = if empty.title.is_empty() { 16.0 } else { 14.0 };
        lines.push(self.centred_text(&empty.body, body_size, 500, 0.62, 4));
        let words = self.node(b"view", 3);
        self.out.prop_string(properties.direction, b"column");
        self.out.prop_string(properties.align, b"center");
        self.out.prop_number(properties.gap, 4.0);
        self.children(words, &lines);
        let mut children = vec![badge, words];

        if let Some((key, title)) = &empty.button {
            children.push(self.button(key, title, Variant::Primary, Size::Medium));
        }

        let column = self.node(b"view", 5);
        self.out.prop_string(properties.direction, b"column");
        self.out.prop_string(properties.align, b"center");
        self.out.prop_number(properties.gap, 16.0);
        self.out
            .prop_quad(properties.padding, [24.0, 48.0, 24.0, 32.0]);
        self.out.prop_string(properties.width, b"fill");
        self.children(column, &children);
        column
    }
}
