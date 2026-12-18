#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Align {
    Auto,
    FlexStart,
    Center,
    FlexEnd,
    #[default]
    Stretch,
    Baseline,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
    Start,
    End,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum BoxSizing {
    #[default]
    BorderBox,
    ContentBox,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dimension {
    Width,
    Height,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Direction {
    #[default]
    Inherit,
    Ltr,
    Rtl,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Display {
    #[default]
    Flex,
    None,
    Contents,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Left,
    Top,
    Right,
    Bottom,
    Start,
    End,
    Horizontal,
    Vertical,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PhysicalEdge {
    Left,
    Top,
    Right,
    Bottom,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FlexDirection {
    #[default]
    Column,
    ColumnReverse,
    Row,
    RowReverse,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gutter {
    Column,
    Row,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Justify {
    #[default]
    Auto,
    FlexStart,
    Center,
    FlexEnd,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
    Stretch,
    Start,
    End,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MeasureMode {
    Undefined,
    Exactly,
    AtMost,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum NodeType {
    #[default]
    Default,
    Text,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
    Scroll,
    Clip,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PositionType {
    Static,
    #[default]
    Relative,
    Absolute,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Wrap {
    #[default]
    NoWrap,
    Wrap,
    WrapReverse,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExperimentalFeature {
    WebFlexBasis,
    FixFlexBasisFitContent,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Errata(pub u32);

impl Errata {
    pub const NONE: Self = Self(0);
    pub const STRETCH_FLEX_BASIS: Self = Self(1);
    pub const ABSOLUTE_POSITION_WITHOUT_INSETS_EXCLUDES_PADDING: Self = Self(2);
    pub const ABSOLUTE_PERCENT_AGAINST_INNER_SIZE: Self = Self(4);
    pub const MIN_SIZE_UNDEFINED_INSTEAD_OF_AUTO: Self = Self(8);
    pub const FLEX_FIRST_PASS_USES_RUNNING_TOTALS: Self = Self(16);
    pub const FIT_CONTENT_ROW_KEEPS_MAX_CONTENT_WIDTH: Self = Self(32);
    pub const PERCENT_HEIGHT_AGAINST_INDEFINITE_OWNER: Self = Self(64);
    pub const FLEX_ITEM_PERCENT_MIN_MAX_AGAINST_CONTAINER_OWNER: Self = Self(128);
    pub const FLEX_FROM_CLAMPED_FLEX_BASIS: Self = Self(256);
    pub const CONTENT_SIZED_PERCENT_WIDTH_UNRESOLVED: Self = Self(512);
    pub const FLEX_ASPECT_RATIO_USES_BORDER_BOX: Self = Self(1024);
    pub const FLEX_ASPECT_RATIO_OVERRIDES_CROSS_SIZE: Self = Self(2048);
    pub const FLEX_FACTOR_SUM_BELOW_ONE_IGNORED: Self = Self(4096);
    pub const ALL: Self = Self(2_147_483_647);
    pub const CLASSIC: Self = Self(2_147_483_646);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}
