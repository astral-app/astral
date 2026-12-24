//! The pinned controls at the top of the Plugins, Design and Marketplace pages, after Unbound's: the search row and
//! the kind switcher, over a hairline cloned from Discord's own row separator that spans the page.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Mutex;

use super::{Builder, Change, Chip, MUTED_TEXT, Role, TRANSLUCENT_FILL, Toolbar, style};

const MAX_SEGMENTS: usize = 5;
const SEGMENT_HEIGHT: f64 = 40.0;
const SEGMENT_INSET: f32 = 4.0;
pub(super) const SEGMENT_SELECTED: u32 = 0x29FF_FFFF;

/// The last switcher drawn, by the hash of its segment keys, and the segment it had selected: a rebuild of the same
/// switcher with another segment selected glides the pill from there.
static LAST_SELECTED: Mutex<Option<(u64, usize)>> = Mutex::new(None);

/// The segment the pill starts on: the previously selected one when this switcher was drawn last with another selected.
fn glides_from(chips: &[Chip], selected: usize) -> Option<usize> {
    let mut hasher = DefaultHasher::new();
    chips.iter().for_each(|chip| chip.key.hash(&mut hasher));
    let keys = hasher.finish();
    let mut last = LAST_SELECTED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let previous = last.replace((keys, selected));

    previous
        .filter(|(previous_keys, index)| *previous_keys == keys && *index != selected)
        .map(|(_, index)| index)
}

/// The switcher's lines: one while its names fit, or two of about the same length.
fn lines(chips: &[Chip]) -> impl Iterator<Item = &[Chip]> {
    let count = chips.len().div_ceil(MAX_SEGMENTS).max(1);

    chips.chunks(chips.len().div_ceil(count).max(1))
}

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

        for line in lines(&toolbar.chips) {
            rows.push(self.chip_row(line));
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

    /// One line of the kind switcher, like Discord's `SegmentedControl` that Unbound uses for the same switch:
    /// a pill track whose segments share its width, never wrapping. The raised pill sits behind the segments and
    /// glides to the newly selected one.
    pub(super) fn chip_row(&mut self, chips: &[Chip]) -> i32 {
        let properties = self.properties;
        let mut children = Vec::with_capacity(chips.len() + 1);

        if let Some(selected) = chips.iter().position(|chip| chip.selected) {
            children.push(self.pill_layer(chips, selected));
        }

        children.extend(chips.iter().map(|chip| self.chip(chip)));
        let track = self.node(b"view", 7);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_string(properties.align, b"center");
        self.long(properties.background, TRANSLUCENT_FILL);
        self.out.prop_number(properties.height, SEGMENT_HEIGHT);
        self.out
            .prop_number(properties.radius, SEGMENT_HEIGHT / 2.0);
        self.out.prop_quad(properties.padding, [SEGMENT_INSET; 4]);
        self.out.prop_string(properties.width, b"fill");
        self.children(track, &children);
        track
    }

    /// The pill behind the segments, between two spacers whose flex counts the segments before and after it, so it
    /// spans exactly one segment; a changed selection tweens the spacers to glide it across.
    fn pill_layer(&mut self, chips: &[Chip], selected: usize) -> i32 {
        let properties = self.properties;
        let last = chips.len() - 1;
        let from = glides_from(chips, selected);
        let shown = from.unwrap_or(selected);
        let height = SEGMENT_HEIGHT - 2.0 * f64::from(SEGMENT_INSET);

        let before = self.node(b"view", 1);
        self.out.prop_number(properties.flex, shown as f64);
        let pill = self.node(b"view", 4);
        self.out.prop_number(properties.flex, 1.0);
        self.out.prop_number(properties.height, height);
        self.out.prop_number(properties.radius, height / 2.0);
        self.long(properties.background, SEGMENT_SELECTED);
        let after = self.node(b"view", 1);
        self.out.prop_number(properties.flex, (last - shown) as f64);

        let layer = self.node(b"view", 6);
        self.flag(properties.absolute, true);
        self.flag(properties.accessibility_hidden, true);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_string(properties.width, b"fill");
        self.out.prop_string(properties.height, b"fill");
        self.out.prop_quad(properties.padding, [SEGMENT_INSET; 4]);
        self.children(layer, &[before, pill, after]);

        if let Some(from) = from {
            super::super::tween::wire_tween_glide(before, after, from, selected, last);
        }

        layer
    }

    /// One segment: an equal share of the track, in the title colour while selected.
    fn chip(&mut self, chip: &Chip) -> i32 {
        let properties = self.properties;
        let identifier = [b"astral.row.".as_slice(), &chip.key].concat();
        let height = SEGMENT_HEIGHT - 2.0 * f64::from(SEGMENT_INSET);
        let node = self.node(b"view", 10);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn chips(keys: &[&str]) -> Vec<Chip> {
        keys.iter()
            .map(|key| Chip {
                key: key.as_bytes().to_vec(),
                title: Vec::new(),
                selected: false,
            })
            .collect()
    }

    #[test]
    fn a_switcher_with_many_kinds_shows_all_of_them_on_two_lines() {
        let lengths = |count| {
            lines(&chips(&vec!["kind"; count]))
                .map(<[Chip]>::len)
                .collect::<Vec<_>>()
        };

        assert_eq!(lengths(0), Vec::<usize>::new());
        assert_eq!(lengths(5), [5]);
        assert_eq!(lengths(6), [3, 3]);
        assert_eq!(lengths(7), [4, 3]);
    }

    #[test]
    fn the_pill_glides_only_when_the_same_switcher_changes_selection() {
        let design = chips(&["themes", "icons", "emoji", "fonts"]);
        let market = chips(&["plugins", "themes"]);
        glides_from(&design, 0);
        assert_eq!(glides_from(&design, 0), None);
        assert_eq!(glides_from(&design, 3), Some(0));
        assert_eq!(glides_from(&market, 1), None);
        assert_eq!(glides_from(&design, 2), None);
    }
}
