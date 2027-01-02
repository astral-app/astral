//! Discord's mobile `Button` and `IconButton`, built natively because the captured settings templates hold no
//! button to clone: pill shaped, brand primary, grey secondary or red destructive, in Discord's `sm` (32pt) and
//! `md` (40pt) sizes, with Discord's pressed fills and a dimmed, inert disabled state.

use super::{
    Builder, Change, DESTRUCTIVE_FILL, LOCKED_OPACITY, Role, SWITCH_ON, generational, style,
};

const SECONDARY_FILL: u32 = 0x3397_979F;
const SECONDARY_PRESSED: u32 = 0x4797_979F;
const PRIMARY_PRESSED: u32 = 0xFF47_52C4;
const DESTRUCTIVE_PRESSED: u32 = 0xFFA1_2D2F;
const ON_FILL_TEXT: u32 = 0xFFFF_FFFF;
const PICTURE_SIZE: f64 = 28.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Variant {
    Primary,
    Secondary,
    Destructive,
}

impl Variant {
    /// The resting and pressed fills.
    const fn fills(self) -> (u32, u32) {
        match self {
            Self::Primary => (SWITCH_ON, PRIMARY_PRESSED),
            Self::Secondary => (SECONDARY_FILL, SECONDARY_PRESSED),
            Self::Destructive => (DESTRUCTIVE_FILL, DESTRUCTIVE_PRESSED),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Size {
    Small,
    Medium,
}

impl Size {
    const fn height(self) -> f64 {
        match self {
            Self::Small => 32.0,
            Self::Medium => 40.0,
        }
    }

    const fn inset(self) -> f32 {
        match self {
            Self::Small => 12.0,
            Self::Medium => 16.0,
        }
    }

    /// Discord's `text-sm/semibold` and `text-md/semibold`.
    const fn font(self) -> f64 {
        match self {
            Self::Small => 14.0,
            Self::Medium => 16.0,
        }
    }

    const fn glyph(self) -> f64 {
        match self {
            Self::Small => 18.0,
            Self::Medium => 20.0,
        }
    }
}

impl Builder<'_> {
    /// A text button whose press reports `astral.row.<key>`.
    pub(super) fn button(&mut self, key: &[u8], label: &[u8], variant: Variant, size: Size) -> i32 {
        let properties = self.properties;
        let identifier = [b"astral.row.".as_slice(), key].concat();
        let (fill, pressed) = variant.fills();
        let height = size.height();
        let button = self.node(b"view", 11);
        self.out
            .prop_string(properties.accessibility_id, &identifier);
        self.out.prop_string(properties.align, b"center");
        self.out.prop_string(properties.justify, b"center");
        self.long(properties.background, fill);
        self.long(properties.active_background, pressed);
        self.out.prop_number(properties.height, height);
        self.out
            .prop_quad(properties.padding, [size.inset(), 0.0, size.inset(), 0.0]);
        self.out.prop_number(properties.radius, height / 2.0);
        self.events(properties.on, b"press");
        self.out.prop_string(properties.role, b"button");
        self.out.prop_number(properties.shrink, 0.0);
        let look = style(size.font(), 600, 1.0, 1, false);

        let text = match variant {
            Variant::Secondary => self.text(label, look),
            Variant::Primary | Variant::Destructive => self.colored_text(label, look, ON_FILL_TEXT),
        };

        self.children(button, &[text]);
        button
    }

    /// A button that is only a picture in its own colours; `label` names it for screen readers.
    pub(super) fn picture_button(&mut self, key: &[u8], label: &[u8], picture: &[u8]) -> i32 {
        let properties = self.properties;
        let identifier = [b"astral.row.".as_slice(), key].concat();
        let side = Size::Small.height();
        let button = self.node(b"view", 9);
        self.out
            .prop_string(properties.accessibility_id, &identifier);
        self.out.prop_string(properties.accessibility_label, label);
        self.out.prop_string(properties.align, b"center");
        self.out.prop_string(properties.justify, b"center");
        self.out.prop_number(properties.width, side);
        self.out.prop_number(properties.height, side);
        self.events(properties.on, b"press");
        self.out.prop_string(properties.role, b"button");
        self.out.prop_number(properties.shrink, 0.0);
        let shown = self.clone_role(
            Role::RowIcon,
            &[
                Change::text(properties.uri, &generational(picture)),
                Change::number(properties.width, PICTURE_SIZE),
                Change::number(properties.height, PICTURE_SIZE),
                Change::drop(properties.margin),
                Change::drop(properties.tint),
            ],
        );
        self.children(button, &[shown]);
        button
    }

    /// A round icon button whose press reports `astral.row.<key>`; disabled, it dims and ignores presses.
    pub(super) fn icon_button(
        &mut self,
        key: &[u8],
        icon: &[u8],
        size: Size,
        enabled: bool,
    ) -> i32 {
        let properties = self.properties;
        let identifier = [b"astral.row.".as_slice(), key].concat();
        let (fill, pressed) = Variant::Secondary.fills();
        let diameter = size.height();
        let button = self.node(b"view", if enabled { 11 } else { 12 });
        self.out
            .prop_string(properties.accessibility_id, &identifier);
        self.out.prop_string(properties.align, b"center");
        self.out.prop_string(properties.justify, b"center");
        self.long(properties.background, fill);
        self.long(properties.active_background, pressed);
        self.out.prop_number(properties.width, diameter);
        self.out.prop_number(properties.height, diameter);
        self.out.prop_number(properties.radius, diameter / 2.0);

        if enabled {
            self.events(properties.on, b"press");
        } else {
            self.flag(properties.accessibility_disabled, true);
            self.out.prop_number(properties.opacity, LOCKED_OPACITY);
        }

        self.out.prop_string(properties.role, b"button");
        self.out.prop_number(properties.shrink, 0.0);
        let glyph = self.icon(icon, size.glyph());
        self.children(button, &[glyph]);
        button
    }
}
