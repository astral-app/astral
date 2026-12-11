//! The pinned controls at the top of the Plugins, Design and Marketplace pages, after Unbound's: the search row and
//! the kind switcher, over a hairline cloned from Discord's own row separator that spans the page.

use super::{Builder, Change, Chip, MUTED_TEXT, Role, TRANSLUCENT_FILL, Toolbar, style};

const MAX_SEGMENTS: usize = 6;
const SEGMENT_HEIGHT: f64 = 40.0;
const SEGMENT_INSET: f32 = 4.0;
const SEGMENT_SELECTED: u32 = 0x29FF_FFFF;

/// Pulls the controls up into the list's top padding, so they sit 12 under the header as on Unbound.
const PULL_UP: f32 = 8.0;

impl Builder<'_> {
    /// The search row and the kind switcher, 12 apart, padded 16 by 12, over a hairline that spans the page past
    /// the list's side insets, as on Unbound's Plugins and Marketplace pages.
    pub(super) fn controls(&mut self, toolbar: &Toolbar) -> i32 {
        let properties = self.properties;
        let mut rows = Vec::new();

        if toolbar.has_controls() {
            rows.push(self.control_row(toolbar));
        }

        if !toolbar.chips.is_empty() {
            rows.push(self.chip_row(&toolbar.chips));
        }

        let inner = self.node(b"view", 4);
        self.out.prop_string(properties.direction, b"column");
        self.out.prop_number(properties.gap, 12.0);
        self.out.prop_string(properties.width, b"fill");
        self.out
            .prop_quad(properties.padding, [0.0, 12.0, 0.0, 12.0]);
        self.children(inner, &rows);
        let line = self.clone_role(
            Role::SeparatorLine,
            &[
                Change::text(properties.width, b"fill"),
                Change::drop(properties.margin),
                Change::drop(properties.padding),
            ],
        );
        // Phoenix sizes a view without a width to its content, so the header fills the list's width explicitly; the
        // controls then line up with the cards below, and the hairline spans the same width.
        let header = self.node(b"view", 3);
        self.out.prop_string(properties.direction, b"column");
        self.out.prop_string(properties.width, b"fill");
        self.out
            .prop_quad(properties.margin, [0.0, -PULL_UP, 0.0, 0.0]);
        self.children(header, &[inner, line]);
        header
    }

    /// The kind switcher on one line, like Discord's `SegmentedControl` that Unbound uses for the same switch:
    /// a pill track whose segments share its width, never wrapping.
    fn chip_row(&mut self, chips: &[Chip]) -> i32 {
        let properties = self.properties;
        let segments: Vec<i32> = chips
            .iter()
            .take(MAX_SEGMENTS)
            .map(|chip| self.chip(chip))
            .collect();
        let track = self.node(b"view", 7);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_string(properties.align, b"center");
        self.long(properties.background, TRANSLUCENT_FILL);
        self.out.prop_number(properties.height, SEGMENT_HEIGHT);
        self.out
            .prop_number(properties.radius, SEGMENT_HEIGHT / 2.0);
        self.out.prop_quad(properties.padding, [SEGMENT_INSET; 4]);
        self.out.prop_string(properties.width, b"fill");
        self.children(track, &segments);
        track
    }

    /// One segment: an equal share of the track, raised and in the title colour while selected.
    fn chip(&mut self, chip: &Chip) -> i32 {
        let properties = self.properties;
        let identifier = [b"astral.row.".as_slice(), &chip.key].concat();
        let height = SEGMENT_HEIGHT - 2.0 * f64::from(SEGMENT_INSET);
        let node = self.node(b"view", 11);
        self.out
            .prop_string(properties.accessibility_id, &identifier);
        self.flag(properties.accessibility_selected, chip.selected);
        self.out.prop_string(properties.role, b"button");
        self.events(properties.on, b"press");
        self.out.prop_string(properties.align, b"center");
        self.out.prop_string(properties.justify, b"center");
        self.out.prop_number(properties.flex, 1.0);
        self.out.prop_number(properties.height, height);
        self.out.prop_number(properties.radius, height / 2.0);
        self.out.prop_quad(properties.padding, [8.0, 0.0, 8.0, 0.0]);
        self.long(
            properties.background,
            if chip.selected { SEGMENT_SELECTED } else { 0 },
        );

        let color = if chip.selected {
            self.template_color(Role::RowTitle, properties.color, 0xFFFB_FBFB)
        } else {
            MUTED_TEXT
        };

        let label = self.colored_text(
            &chip.title,
            style(14.0, 600, 1.0, 1, false).shrinking(),
            color,
        );
        self.children(node, &[label]);
        node
    }
}
