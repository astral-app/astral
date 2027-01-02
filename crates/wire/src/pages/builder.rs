use super::{
    AstralWireProperties, BuiltSection, CRITICAL_TEXT, Card, Change, Chip, Edit, LOCKED_OPACITY,
    MAX_PAGE_NODES, MUTED_TEXT, ON_LIGHT, Op, Out, PLAIN_SEPARATOR, Page, PageSpec, ROW_SEGMENTED,
    Role, Row, SLIDER_INACTIVE, Search, SearchNodes, Section, Size, Span, THUMB, TRANSLUCENT_FILL,
    Tag, Toolbar, Variant, c_int, card, clone_creation, corner, generational, is_dark,
    put_children, shown_rows, signature, switch_look, take_animated_switch, untinted_icon,
};

const ROUND_RADIUS: f64 = 9999.0;
const ROW_MUTED_OPACITY: f64 = 0.62;
const ROW_DETAIL_LINE: f64 = 20.0;
const ROW_DETAIL_SIZE: f64 = 16.0;
const ROW_SUBTITLE_LINE: f64 = 18.0;
const ROW_SUBTITLE_SIZE: f64 = 14.0;
const TIMELINE_HEIGHT: f64 = 6.0;
const TIMELINE_SCALE: i64 = 1000;
const ROW_TIMELINE: c_int = 11;
const ROW_DANGER: c_int = 8;
const ROW_NUMBER: c_int = 6;
const ROW_SELECTED: c_int = 4;
const ROW_SWITCH_LINK: c_int = 3;
const ROW_INFO: c_int = 2;
const ROW_SWITCH: c_int = 1;
const ROW_LINK: c_int = 0;
const SEARCH_CLEAR_SIZE: f64 = 24.0;
/// The row action that empties a search, followed by the search key; settings/pages.rs `action` handles it.
const SEARCH_CLEAR_ACTION: &[u8] = b"search-clear.";
const SEARCH_PREFIX: &[u8] = b"astral.search.";
const SEARCH_TEXT_SIZE: f64 = 16.0;
const SEARCH_ICON_SIZE: f64 = 18.0;
const SEARCH_HEIGHT: f64 = 40.0;
const SLIDER_ACTIVE: u32 = 0xFF58_65F2;
/// A longer version line would squeeze the description next to it.
const SHORT_VERSION: usize = 16;

#[derive(Clone, Copy)]
pub(super) struct Style {
    pub(super) size: f64,
    pub(super) weight: i32,
    pub(super) opacity: f64,
    pub(super) lines: i32,
    pub(super) grow: bool,
    /// Gives up width in a crowded row, truncating instead of overflowing.
    pub(super) shrink: bool,
}

pub(super) const fn style(size: f64, weight: i32, opacity: f64, lines: i32, grow: bool) -> Style {
    Style {
        size,
        weight,
        opacity,
        lines,
        grow,
        shrink: false,
    }
}

impl Style {
    pub(super) const fn shrinking(self) -> Self {
        Self {
            shrink: true,
            ..self
        }
    }
}

pub(super) struct Builder<'a> {
    pub(super) out: Out,
    pub(super) page: &'a mut Page,
    pub(super) templates: &'a [Option<Vec<u8>>],
    pub(super) properties: AstralWireProperties,
}

impl Builder<'_> {
    pub(super) fn light(&self) -> bool {
        is_dark(self.template_color(Role::RowTitle, self.properties.color, THUMB))
    }

    pub(super) fn rows_take_presses(&self) -> bool {
        self.template_color(Role::Row, self.properties.active_background, 0) != 0
    }

    pub(super) fn shade(&self, color: u32) -> u32 {
        let on_light = ON_LIGHT.iter().find(|(dark, _)| *dark == color);

        match on_light {
            Some((_, light)) if self.light() => *light,
            _ => color,
        }
    }

    pub(super) fn allocate(&mut self) -> i32 {
        if self.page.ids.is_empty() {
            self.page.next_id = self.page.first_id;
        }

        let id = self.page.next_id;
        self.page.next_id += 1;

        if self.page.ids.len() < MAX_PAGE_NODES {
            self.page.ids.push(id);
        }

        id
    }

    pub(super) fn clone_role(&mut self, role: Role, changes: &[Change]) -> i32 {
        let id = self.allocate();

        match &self.templates[role as usize] {
            Some(template) => {
                let span = Span {
                    op: 1,
                    id: 0,
                    start: 0,
                    end: template.len(),
                    children: 0,
                    child_count: 0,
                };

                clone_creation(&mut self.out, template, &span, id, changes);
            }
            None => self.out.failed = 1,
        }

        id
    }

    pub(super) fn node(&mut self, kind: &[u8], properties: u16) -> i32 {
        let id = self.allocate();
        self.out.put_op(Op::Create);
        self.out.put(&id.to_le_bytes());
        self.out.put16(kind.len() as u16);
        self.out.put(kind);
        self.out.prop_count(properties);
        id
    }

    pub(super) fn children(&mut self, parent: i32, children: &[i32]) {
        put_children(&mut self.out, parent, children);
    }

    pub(super) fn long(&mut self, property: u16, value: u32) {
        let value = self.shade(value);
        self.out.put16(property);
        self.out.put_tag(Tag::Long);
        self.out.put(&i64::from(value).to_le_bytes());
    }

    pub(super) fn flag(&mut self, property: u16, value: bool) {
        self.out.put16(property);
        self.out.put8(if value { 2 } else { 1 });
    }

    pub(super) fn event_list(&mut self, property: u16, events: &[&[u8]]) {
        self.out.put16(property);
        self.out.put_tag(Tag::Array);
        self.out.put32(events.len() as u32);

        for event in events {
            self.out.put_tag(Tag::String);
            self.out.put_string(event);
        }
    }

    pub(super) fn events(&mut self, property: u16, event: &[u8]) {
        self.out.put16(property);
        self.out.put_tag(Tag::Array);
        self.out.put32(1);
        self.out.put_tag(Tag::String);
        self.out.put_string(event);
    }

    pub(super) fn template_color(&self, role: Role, wanted: u16, fallback: u32) -> u32 {
        let Some(template) = &self.templates[role as usize] else {
            return fallback;
        };

        let span = Span {
            op: 1,
            id: 0,
            start: 0,
            end: template.len(),
            children: 0,
            child_count: 0,
        };

        let (mut cursor, count) = crate::format::property_cursor(template, &span);

        for _ in 0..count {
            if cursor.failed() {
                break;
            }

            let property = cursor.read16();
            let tag = cursor.read8();

            if property == wanted && (tag == Tag::Int || tag == Tag::Long) {
                return cursor.read32();
            }

            cursor.skip_value(tag, 0);
        }

        fallback
    }

    pub(super) fn switch(&mut self, key: &[u8], on: bool) -> i32 {
        self.switch_with(key, on, true)
    }

    pub(super) fn switch_with(&mut self, key: &[u8], on: bool, interactive: bool) -> i32 {
        let properties = self.properties;
        let animated = take_animated_switch(key);
        let shown = on != animated;
        let light = self.light();
        let look = switch_look(shown, light);
        let identifier = [b"astral.switch.".as_slice(), key].concat();
        let track = self.node(b"view", 14);
        self.flag(properties.accessibility_hidden, true);
        self.out
            .prop_string(properties.accessibility_id, &identifier);
        self.out.prop_string(properties.align, b"stretch");

        if shown {
            self.long(properties.background, look.track);
        } else {
            self.out.prop_int(properties.background, look.track as i32);
        }

        self.out
            .prop_int(properties.border_color, look.border as i32);
        self.out.prop_number(properties.border_width, 1.0);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_number(properties.height, 28.0);

        if interactive {
            self.events(properties.on, b"press");
        } else {
            self.out.prop_number(properties.opacity, LOCKED_OPACITY);
        }

        self.out.prop_quad(properties.padding, [4.0; 4]);
        self.out.prop_string(properties.press_feedback, b"none");
        self.out.prop_number(properties.radius, 16.0);
        self.out.prop_number(properties.width, 56.0);
        self.flag(properties.exact_hit_area, true);
        let thumb = self.node(b"view", 8);
        self.out.prop_string(properties.align, b"center");
        self.long(properties.background, switch_look(on, light).thumb);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_number(properties.height, 20.0);
        self.out.prop_string(properties.justify, b"center");
        self.out.prop_number(properties.radius, 9999.0);
        self.out.prop_number(properties.translate_x, look.offset);
        self.out.prop_number(properties.width, 20.0);
        self.children(track, &[thumb]);

        if animated {
            crate::tween::wire_tween_slide(
                thumb,
                track,
                look.slide(),
                switch_look(on, light).slide(),
            );
        }

        track
    }

    pub(super) fn slider(&mut self, row: &Row) -> i32 {
        let properties = self.properties;
        let steps = if row.steps > 0 { row.steps } else { 1 };
        let identifier = [format!("astral.slider.{steps}.").as_bytes(), &row.key].concat();
        let wrap = self.node(b"view", 3);
        self.out.prop_string(properties.align, b"stretch");
        self.out
            .prop_quad(properties.padding, [16.0, 0.0, 16.0, 12.0]);
        self.out.prop_string(properties.width, b"fill");
        let slider = self.node(b"slider", 9);
        self.out
            .prop_string(properties.accessibility_id, &identifier);
        self.out
            .prop_string(properties.accessibility_label, &row.title);
        self.out.prop_number(properties.height, 40.0);
        self.out.prop_string(properties.width, b"fill");
        self.out.prop_int(properties.value, row.position);
        self.out.prop_int(properties.steps, steps);
        self.long(properties.min_track_tint, SLIDER_ACTIVE);
        self.long(properties.max_track_tint, SLIDER_INACTIVE);
        self.events(properties.on, b"change");
        self.children(wrap, &[slider]);
        wrap
    }

    pub(super) fn timeline_spacer(&mut self, share: i64) -> i32 {
        let spacer = self.node(b"view", 1);
        self.out.prop_number(self.properties.flex, share as f64);
        spacer
    }

    pub(super) fn timeline_bar(&mut self, row: &Row) -> i32 {
        let properties = self.properties;
        let start = i64::from(row.steps).clamp(0, TIMELINE_SCALE - 1);
        let length = i64::from(row.position).clamp(1, TIMELINE_SCALE - start);
        let rest = TIMELINE_SCALE - start - length;
        let wrap = self.node(b"view", 3);
        self.out.prop_string(properties.align, b"stretch");
        self.out
            .prop_quad(properties.padding, [16.0, 0.0, 16.0, 14.0]);
        self.out.prop_string(properties.width, b"fill");
        let track = self.node(b"view", 5);
        self.flag(properties.accessibility_hidden, true);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_number(properties.height, TIMELINE_HEIGHT);
        self.out
            .prop_number(properties.radius, TIMELINE_HEIGHT / 2.0);
        self.long(properties.background, SLIDER_INACTIVE);
        let before = self.timeline_spacer(start);
        let busy = self.node(b"view", 3);
        self.out.prop_number(properties.flex, length as f64);
        self.out
            .prop_number(properties.radius, TIMELINE_HEIGHT / 2.0);
        self.long(properties.background, SLIDER_ACTIVE);
        let after = self.timeline_spacer(rest);
        self.children(track, &[before, busy, after]);
        self.children(wrap, &[track]);
        wrap
    }

    pub(super) fn spec_row(
        &mut self,
        row: &Row,
        segments: &[Chip],
        first: bool,
        last: bool,
    ) -> i32 {
        let properties = self.properties;
        let identifier = [b"astral.row.".as_slice(), &row.key].concat();
        let mut row_changes = vec![
            Change::text(properties.accessibility_id, &identifier),
            Change::text(properties.accessibility_label, &row.title),
            corner(properties.radius_top_left, first),
            corner(properties.radius_top_right, first),
            corner(properties.radius_bottom_left, last),
            corner(properties.radius_bottom_right, last),
        ];

        if row.kind == ROW_INFO
            || row.kind == ROW_NUMBER
            || row.kind == ROW_SEGMENTED
            || row.kind == ROW_TIMELINE
        {
            row_changes.push(Change::drop(properties.on));
        }

        if row.kind == ROW_SWITCH {
            if !self.rows_take_presses() {
                row_changes.push(Change::drop(properties.on));
            }

            row_changes.push(Change::text(properties.role, b"switch"));
        }

        let row_id = self.clone_role(Role::Row, &row_changes);
        let content = self.clone_role(Role::RowContent, &[]);
        let has_icon = row.has_icon();
        let icon_source = row
            .icon
            .clone()
            .unwrap_or_else(|| b"res://ic_mana_sparkles".to_vec());
        let remote_icon = icon_source.starts_with(b"https:");
        let image_icon =
            icon_source.starts_with(b"data:") || remote_icon || untinted_icon(&icon_source);
        let danger = row.kind == ROW_DANGER;
        let mut icon_changes = vec![Change::text(properties.uri, &generational(&icon_source))];

        if image_icon {
            icon_changes.push(Change::drop(properties.tint));
        } else if danger {
            icon_changes.push(Change::color(properties.tint, self.shade(CRITICAL_TEXT)));
        }

        if remote_icon {
            icon_changes.push(Change::number(properties.radius, ROUND_RADIUS));
        }

        let icon = if has_icon {
            self.clone_role(Role::RowIcon, &icon_changes)
        } else {
            0
        };

        let has_subtitle = !row.subtitle.is_empty();
        let mut title_changes = vec![
            Change::text(properties.text, &row.title),
            if has_subtitle {
                Change::drop(properties.flex)
            } else {
                Change::number(properties.flex, 1.0)
            },
        ];

        if danger {
            title_changes.push(Change::color(properties.color, self.shade(CRITICAL_TEXT)));
        }

        let mut title = self.clone_role(Role::RowTitle, &title_changes);

        if has_subtitle {
            let column = self.node(b"view", 4);
            self.out.prop_string(properties.direction, b"column");
            self.out.prop_number(properties.flex, 1.0);
            self.out.prop_number(properties.gap, 2.0);
            self.out.prop_quad(properties.margin, [0.0, 0.0, 8.0, 0.0]);
            let subtitle = self.clone_role(
                Role::RowTitle,
                &[
                    Change::text(properties.text, &row.subtitle),
                    Change::number(properties.font_size, ROW_SUBTITLE_SIZE),
                    Change::number(properties.line_height, ROW_SUBTITLE_LINE),
                    Change::number(properties.opacity, ROW_MUTED_OPACITY),
                    Change {
                        property: properties.max_lines,
                        edit: Edit::Integer(3),
                    },
                    Change::drop(properties.flex),
                ],
            );
            self.children(column, &[title, subtitle]);
            title = column;
        }

        let mut children = if has_icon {
            vec![icon, title]
        } else {
            vec![title]
        };

        if !row.detail.is_empty() {
            children.push(self.clone_role(
                Role::RowTitle,
                &[
                    Change::text(properties.text, &row.detail),
                    Change::number(properties.font_size, ROW_DETAIL_SIZE),
                    Change::number(properties.line_height, ROW_DETAIL_LINE),
                    Change::number(properties.opacity, ROW_MUTED_OPACITY),
                    Change {
                        property: properties.max_lines,
                        edit: Edit::Integer(1),
                    },
                    Change::drop(properties.flex),
                ],
            ));
        }

        if let Some(button) = &row.button {
            let variant = if button.destructive {
                Variant::Destructive
            } else {
                Variant::Secondary
            };

            let pill = match &button.picture {
                Some(picture) => self.picture_button(&button.key, &button.title, picture),
                None => self.button(&button.key, &button.title, variant, Size::Small),
            };
            let spaced = self.node(b"view", 1);
            self.out.prop_quad(properties.margin, [8.0, 0.0, 0.0, 0.0]);
            self.children(spaced, &[pill]);
            children.push(spaced);
        }

        match row.kind {
            ROW_LINK => {
                let trailing = self.clone_role(Role::RowTrailing, &[]);
                let chevron = self.clone_role(Role::RowChevron, &[]);
                self.children(trailing, &[chevron]);
                children.push(trailing);
            }
            ROW_SELECTED => {
                let trailing = self.clone_role(Role::RowTrailing, &[]);
                let check = self.clone_role(
                    Role::RowChevron,
                    &[Change::text(
                        properties.uri,
                        &generational(b"res://ic_mana_checkmark_large_bold"),
                    )],
                );
                self.children(trailing, &[check]);
                children.push(trailing);
            }
            ROW_SWITCH | ROW_SWITCH_LINK => {
                let trailing = self.node(b"view", 2);
                self.out.prop_string(properties.align, b"stretch");
                self.out.prop_quad(properties.margin, [18.0, 0.0, 0.0, 0.0]);
                let switch = self.switch(&row.key, row.on);
                self.children(trailing, &[switch]);
                children.push(trailing);
            }
            _ => {}
        }

        self.children(content, &children);

        if row.kind == ROW_SEGMENTED && !segments.is_empty() {
            let column = self.node(b"view", 2);
            self.out.prop_string(properties.direction, b"column");
            self.out.prop_number(properties.flex, 1.0);
            let wrap = self.node(b"view", 2);
            self.out
                .prop_quad(properties.padding, [16.0, 0.0, 16.0, 12.0]);
            self.out.prop_string(properties.width, b"fill");
            let control = self.chip_row(segments);
            self.children(wrap, &[control]);
            self.children(column, &[content, wrap]);
            self.children(row_id, &[column]);
            return row_id;
        }

        if row.kind == ROW_NUMBER {
            let column = self.node(b"view", 2);
            self.out.prop_string(properties.direction, b"column");
            self.out.prop_number(properties.flex, 1.0);
            let slider = self.slider(row);
            self.children(column, &[content, slider]);
            self.children(row_id, &[column]);
            return row_id;
        }

        if row.kind == ROW_TIMELINE {
            let column = self.node(b"view", 2);
            self.out.prop_string(properties.direction, b"column");
            self.out.prop_number(properties.flex, 1.0);
            let bar = self.timeline_bar(row);
            self.children(column, &[content, bar]);
            self.children(row_id, &[column]);
            return row_id;
        }

        self.children(row_id, &[content]);
        row_id
    }

    pub(super) fn colored_text(&mut self, text: &[u8], style: Style, color: u32) -> i32 {
        let Style {
            size,
            weight,
            opacity,
            lines,
            grow,
            shrink,
        } = style;
        let properties = self.properties;
        let node = self.node(
            b"text",
            6 + u16::from(lines > 0) + u16::from(grow) + 2 * u16::from(shrink),
        );
        self.out.prop_string(properties.text, text);
        self.long(properties.color, color);
        self.out.prop_number(properties.font_size, size);
        self.out.prop_int(properties.font_weight, weight);
        self.out.prop_number(properties.line_height, size + 4.0);
        self.out.prop_number(properties.opacity, opacity);

        if lines > 0 {
            self.out.prop_int(properties.max_lines, lines);
        }

        if grow {
            self.out.prop_number(properties.flex, 1.0);
        }

        if shrink {
            self.out.prop_number(properties.shrink, 1.0);
            self.out.prop_number(properties.min_width, 0.0);
        }

        node
    }

    pub(super) fn text(&mut self, text: &[u8], style: Style) -> i32 {
        let color = self.template_color(Role::RowTitle, self.properties.color, 0xFFFB_FBFB);
        self.colored_text(text, style, color)
    }

    pub(super) fn icon(&mut self, source: &[u8], size: f64) -> i32 {
        let properties = self.properties;
        self.clone_role(
            Role::RowIcon,
            &[
                Change::text(properties.uri, &generational(source)),
                Change::number(properties.width, size),
                Change::number(properties.height, size),
                Change::drop(properties.margin),
            ],
        )
    }

    pub(super) fn search_field(&mut self, search: &Search) -> i32 {
        let properties = self.properties;
        let color = self.template_color(Role::RowTitle, properties.color, 0xFFFB_FBFB);
        let glyph = self.icon(b"res://ic_mana_magnifying_glass", SEARCH_ICON_SIZE);
        let input = self.node(b"input", 10);
        self.out.prop_string(
            properties.accessibility_id,
            &[SEARCH_PREFIX, &search.key].concat(),
        );
        self.out.prop_string(properties.value, &search.value);
        self.out
            .prop_string(properties.placeholder, &search.placeholder);
        self.long(properties.placeholder_color, MUTED_TEXT);
        self.long(properties.color, color);
        self.out.prop_number(properties.font_size, SEARCH_TEXT_SIZE);
        self.out.prop_number(properties.flex, 1.0);
        // The text box keeps room for descenders, which leaves the letters 1pt above the glyph's centre.
        self.out.prop_number(properties.height, SEARCH_HEIGHT);
        self.out.prop_quad(properties.padding, [0.0, 2.0, 0.0, 0.0]);
        self.event_list(properties.on, &[b"changeText", b"submit"]);
        let field = self.node(b"view", 8);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_string(properties.align, b"center");
        self.out.prop_number(properties.gap, 8.0);
        self.long(properties.background, TRANSLUCENT_FILL);
        self.out.prop_number(properties.radius, SEARCH_HEIGHT / 2.0);
        self.out.prop_number(properties.height, SEARCH_HEIGHT);
        self.out
            .prop_quad(properties.padding, [14.0, 0.0, 14.0, 0.0]);
        self.out.prop_number(properties.flex, 1.0);
        let shown = !search.value.is_empty();
        let clear = self.search_clear(&search.key, shown);
        self.page.search = Some(SearchNodes {
            input,
            clear,
            shown,
        });
        self.children(field, &[glyph, input, clear]);

        field
    }

    /// Discord's search bar shows a clear button once the field has text; a press empties the query.
    pub(super) fn search_clear(&mut self, key: &[u8], shown: bool) -> i32 {
        let properties = self.properties;
        let glyph = self.icon(b"res://ic_mana_circle_x", SEARCH_ICON_SIZE);
        let button = self.node(b"view", 9);
        self.out.prop_bool(properties.hidden, !shown);
        self.out.prop_string(
            properties.accessibility_id,
            &[b"astral.row.".as_slice(), SEARCH_CLEAR_ACTION, key].concat(),
        );
        self.out.prop_string(properties.align, b"center");
        self.out.prop_string(properties.justify, b"center");
        self.out.prop_number(properties.width, SEARCH_CLEAR_SIZE);
        self.out.prop_number(properties.height, SEARCH_CLEAR_SIZE);
        self.events(properties.on, b"press");
        self.out.prop_string(properties.role, b"button");
        self.out.prop_number(properties.shrink, 0.0);
        self.children(button, &[glyph]);

        button
    }

    /// Builds or reuses the pinned controls. A reused search field keeps its native text and focus while typing, so
    /// only the clear button's visibility, and the emptied value after a clear, are updated in place.
    pub(super) fn search_controls(&mut self, toolbar: &Toolbar) -> i32 {
        let previous = self.page.search.take();
        let root = self.reuse_or_build(toolbar.controls_signature(), |builder| {
            builder.controls(toolbar)
        });

        if self.page.search.is_some() {
            return root;
        }

        let (Some(mut nodes), Some(search)) = (previous, &toolbar.search) else {
            return root;
        };

        let shown = !search.value.is_empty();

        if shown != nodes.shown {
            let properties = self.properties;
            self.out.update(nodes.clear, 1);
            self.out.prop_bool(properties.hidden, !shown);

            if !shown {
                self.out.update(nodes.input, 1);
                self.out.prop_string(properties.value, b"");
            }

            nodes.shown = shown;
        }

        self.page.search = Some(nodes);

        root
    }

    pub(super) fn control_row(&mut self, toolbar: &Toolbar) -> i32 {
        let properties = self.properties;
        let mut children = Vec::new();

        match &toolbar.search {
            Some(search) => children.push(self.search_field(search)),
            None => {
                let spacer = self.node(b"view", 1);
                self.out.prop_number(properties.flex, 1.0);
                children.push(spacer);
            }
        }

        for (key, icon) in &toolbar.buttons {
            children.push(self.icon_button(key, icon, Size::Medium, true));
        }

        let row = self.node(b"view", 4);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_string(properties.align, b"center");
        self.out.prop_number(properties.gap, 8.0);
        self.out.prop_string(properties.width, b"fill");
        self.children(row, &children);
        row
    }

    pub(super) fn card(&mut self, card: &Card) -> i32 {
        let properties = self.properties;
        let settings_key = [b"settings.".as_slice(), &card.key].concat();
        let overflow_key = [b"more.".as_slice(), &card.key].concat();
        let tile = self.node(b"view", 7);
        self.out.prop_string(properties.align, b"center");
        self.out.prop_string(properties.justify, b"center");
        self.long(properties.background, TRANSLUCENT_FILL);
        self.out.prop_number(properties.width, card::TILE_SIZE);
        self.out.prop_number(properties.height, card::TILE_SIZE);
        self.out.prop_number(properties.radius, 12.0);
        self.out.prop_number(properties.shrink, 0.0);
        let glyph = self.icon(card.icon.as_deref().unwrap_or(b"res://astral_plug"), 22.0);
        self.children(tile, &[glyph]);
        let mut heading_children = vec![self.card_title(card)];

        if !card.authors.is_empty() {
            heading_children.push(self.authors(card));
        }

        // Title (20) + gap (2) + authors (18) fill the 40pt icon tile exactly, so both lines sit flush with it.
        let heading = self.node(b"view", 5);
        self.out.prop_string(properties.direction, b"column");
        self.out.prop_string(properties.justify, b"center");
        self.out.prop_number(properties.flex, 1.0);
        self.out.prop_number(properties.gap, card::HEADING_GAP);
        self.out.prop_number(properties.min_width, 0.0);
        self.children(heading, &heading_children);
        let mut actions_children = Vec::new();

        if let Some(label) = &card.action {
            let variant = if card.action_primary {
                Variant::Primary
            } else {
                Variant::Secondary
            };

            if card.menu {
                actions_children.push(self.icon_button(
                    &overflow_key,
                    b"res://ic_mana_more_horizontal",
                    Size::Small,
                    true,
                ));
            }

            actions_children.push(match &card.action_picture {
                Some((key, picture)) => self.picture_button(key, label, picture),
                None => self.button(&card.key, label, variant, Size::Small),
            });
        } else {
            if card.has_settings {
                actions_children.push(self.icon_button(
                    &settings_key,
                    b"res://ic_mana_settings",
                    Size::Small,
                    card.on,
                ));
            }

            actions_children.push(self.icon_button(
                &overflow_key,
                b"res://ic_mana_more_horizontal",
                Size::Small,
                true,
            ));
            actions_children.push(self.switch_with(&card.key, card.on, !card.locked));
        }

        let actions = self.node(b"view", 4);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_string(properties.align, b"center");
        self.out.prop_number(properties.gap, 8.0);
        self.out.prop_number(properties.shrink, 0.0);
        self.children(actions, &actions_children);
        let top = self.node(b"view", 4);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_string(properties.align, b"center");
        self.out.prop_number(properties.gap, 12.0);
        self.out.prop_string(properties.width, b"fill");
        self.children(top, &[tile, heading, actions]);
        let mut bottom_children = Vec::new();
        let tags_below = !card.description.is_empty() && card.version.len() > SHORT_VERSION;

        if card.description.is_empty() {
            let spacer = self.node(b"view", 1);
            self.out.prop_number(properties.flex, 1.0);
            bottom_children.push(spacer);
        } else {
            bottom_children.push(self.text(&card.description, style(14.0, 400, 1.0, 0, true)));
        }

        let tags = self.card_tags(card);

        if !tags_below {
            bottom_children.extend(tags);
        }

        let bottom = self.node(b"view", 3);
        self.out.prop_string(properties.direction, b"row");
        self.out.prop_string(properties.align, b"end");
        self.out.prop_number(properties.gap, 12.0);
        self.children(bottom, &bottom_children);
        let mut card_children = vec![top, bottom];

        if let Some(preview) = &card.preview {
            card_children.push(self.card_preview(preview));
        }

        if let Some(tags) = tags.filter(|_| tags_below) {
            let row = self.node(b"view", 1);
            self.out.prop_string(properties.direction, b"row");
            self.children(row, &[tags]);
            card_children.push(row);
        }

        // A conflict's detail shows on a running plugin too; only a failed one dims.
        if !card.error.is_empty() {
            card_children.push(self.card_error(&card.error));
        }

        let (background, border) = self.card_surface();
        let node = self.node(b"view", if card.opens { 11 } else { 9 });

        if card.opens {
            let identifier = [b"astral.row.open.".as_slice(), &card.key].concat();
            self.out
                .prop_string(properties.accessibility_id, &identifier);
            self.events(properties.on, b"press");
        }

        self.out.prop_string(properties.direction, b"column");
        self.out.prop_number(properties.gap, 6.0);
        self.out.prop_quad(properties.padding, [16.0; 4]);
        self.long(properties.background, background);
        self.out.prop_number(properties.radius, 16.0);
        self.long(properties.border_color, border);
        self.out.prop_number(properties.border_width, 1.0);
        self.out.prop_number(
            properties.opacity,
            if card.failed {
                card::FAILED_OPACITY
            } else {
                1.0
            },
        );
        self.out.prop_string(properties.width, b"fill");
        self.children(node, &card_children);
        node
    }

    pub(super) fn card_list(&mut self, page: &PageSpec) -> i32 {
        let properties = self.properties;
        let mut children = Vec::new();
        let mut group: &[u8] = &[];

        for card in &page.cards {
            if !card.group.is_empty() && card.group != group {
                group = &card.group;
                children.push(self.clone_role(
                    Role::SeparatorLine,
                    &[
                        Change::text(properties.width, b"fill"),
                        Change::drop(properties.margin),
                        Change::drop(properties.padding),
                    ],
                ));
                children.push(
                    self.clone_role(Role::GroupHeader, &[Change::text(properties.text, group)]),
                );
            }

            children
                .push(self.reuse_or_build(signature("card", card), |builder| builder.card(card)));
        }

        let list = self.node(b"view", 4);
        self.out.prop_string(properties.direction, b"column");
        self.out.prop_number(properties.gap, 12.0);
        self.out.prop_string(properties.width, b"fill");
        self.out.prop_quad(properties.margin, [0.0, 4.0, 0.0, 8.0]);
        self.children(list, &children);
        list
    }

    pub(super) fn reuse_or_build(
        &mut self,
        signature: String,
        build: impl FnOnce(&mut Self) -> i32,
    ) -> i32 {
        if let Some(index) = self
            .page
            .reusable
            .iter()
            .position(|built| built.signature == signature)
        {
            let built = self.page.reusable.remove(index);
            let root = built.root;
            self.page.ids.extend_from_slice(&built.ids);
            self.page.built.push(built);
            return root;
        }

        let start = self.page.ids.len();
        let root = build(self);
        let ids = self.page.ids[start..].to_vec();
        self.page.built.push(BuiltSection {
            signature,
            root,
            ids,
        });
        root
    }

    pub(super) fn sections(&mut self, page: &PageSpec) -> Vec<i32> {
        let mut sections = Vec::new();

        if let Some(header) = &page.header {
            sections.push(self.reuse_or_build(signature("header", header), |builder| {
                builder.plugin_header(header)
            }));
        }

        if !page.pictures.is_empty() {
            sections.push(
                self.reuse_or_build(signature("pictures", &page.pictures), |builder| {
                    builder.picture_strip(&page.pictures)
                }),
            );
        }

        if let Some(toolbar) = &page.toolbar
            && (toolbar.has_controls() || !toolbar.chips.is_empty())
        {
            sections.push(self.search_controls(toolbar));
        }

        if let Some(hero) = &page.hero {
            sections
                .push(self.reuse_or_build(signature("hero", hero), |builder| builder.hero(hero)));
        }

        if !page.tiles.is_empty() {
            sections.push(
                self.reuse_or_build(signature("tiles", &page.tiles), |builder| {
                    builder.tiles(&page.tiles)
                }),
            );
        }

        if !page.cards.is_empty() {
            sections.push(self.card_list(page));
        } else if let Some(empty) = &page.empty {
            sections.push(self.reuse_or_build(signature("empty", empty), |builder| {
                builder.empty_state(empty)
            }));
        }

        for section in &page.sections {
            sections.push(
                self.reuse_or_build(signature("section", section), |builder| {
                    builder.section(section)
                }),
            );
        }

        sections
    }

    pub(super) fn section(&mut self, section: &Section) -> i32 {
        let properties = self.properties;

        {
            let group = self.clone_role(Role::Group, &[]);
            let header = (!section.title.is_empty()).then(|| {
                self.clone_role(
                    Role::GroupHeader,
                    &[Change::text(properties.text, &section.title)],
                )
            });
            let card = self.clone_role(Role::Card, &[]);
            let mut card_children = Vec::new();

            let shown = shown_rows(&section.rows);

            for (index, (row, segments)) in shown.iter().enumerate() {
                if card_children.len() >= 62 {
                    break;
                }

                if index > 0 {
                    let above = &shown[index - 1].0;

                    let changes: &[Change] = if above.has_icon() {
                        &[]
                    } else {
                        &[Change {
                            property: properties.padding,
                            edit: Edit::Quad(PLAIN_SEPARATOR),
                        }]
                    };

                    let separator = self.clone_role(Role::Separator, changes);
                    let line = self.clone_role(Role::SeparatorLine, &[]);
                    self.children(separator, &[line]);
                    card_children.push(separator);
                }

                card_children.push(self.spec_row(
                    row,
                    segments,
                    index == 0,
                    index + 1 == shown.len(),
                ));
            }

            match header {
                Some(header) => self.children(group, &[header, card]),
                None => self.children(group, &[card]),
            }

            self.children(card, &card_children);
            group
        }
    }
}
