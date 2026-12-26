#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Tag {
    Null = 0,
    False = 1,
    True = 2,
    Int = 3,
    Long = 4,
    Double = 5,
    String = 6,
    Array = 7,
    Map = 8,
    Quad = 9,
    Object = 10,
    Words = 11,
    WordRef = 12,
}

impl Tag {
    pub const fn parse(byte: u8) -> Option<Tag> {
        Some(match byte {
            0 => Tag::Null,
            1 => Tag::False,
            2 => Tag::True,
            3 => Tag::Int,
            4 => Tag::Long,
            5 => Tag::Double,
            6 => Tag::String,
            7 => Tag::Array,
            8 => Tag::Map,
            9 => Tag::Quad,
            10 => Tag::Object,
            11 => Tag::Words,
            12 => Tag::WordRef,
            _ => return None,
        })
    }

    pub const fn flag(value: bool) -> Tag {
        if value { Tag::True } else { Tag::False }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Op {
    Create = 1,
    Update = 2,
    SetChildren = 3,
    Remove = 4,
    SetRoot = 5,
    SetFocus = 6,
    Command = 7,
    Commit = 8,
    SharedValues = 9,
    EditChildren = 10,
    ViewSignal = 11,
    ChildSubset = 12,
    BackPlan = 13,
}

impl Op {
    pub const fn parse(byte: u8) -> Option<Op> {
        Some(match byte {
            1 => Op::Create,
            2 => Op::Update,
            3 => Op::SetChildren,
            4 => Op::Remove,
            5 => Op::SetRoot,
            6 => Op::SetFocus,
            7 => Op::Command,
            8 => Op::Commit,
            9 => Op::SharedValues,
            10 => Op::EditChildren,
            11 => Op::ViewSignal,
            12 => Op::ChildSubset,
            13 => Op::BackPlan,
            _ => return None,
        })
    }
}

/// One piece of an operation, in the order it is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The view the operation changes.
    View,
    /// Another view it names.
    Other,
    /// A flag, and a view when it is set.
    Optional,
    /// A small number in one byte.
    Kind,
    /// How many children an edit keeps or drops.
    Count,
    /// Text with its length in two bytes.
    Name,
    /// Property numbers, each with a tagged value.
    Properties,
    /// A tagged value.
    Value,
    /// A counted list of view or value numbers.
    Ids,
    /// A counted list of entries that each have these parts.
    Many(&'static [Part]),
}

impl Op {
    /// What follows the operation's own byte. Everything that walks a batch reads it from here.
    pub const fn layout(self) -> &'static [Part] {
        match self {
            Op::Create => &[Part::View, Part::Name, Part::Properties],
            Op::Update => &[Part::View, Part::Properties],
            Op::SetChildren | Op::ChildSubset => &[Part::View, Part::Ids],
            Op::Remove | Op::SharedValues => &[Part::Ids],
            Op::SetRoot | Op::ViewSignal => &[Part::View],
            Op::SetFocus => &[Part::Optional],
            Op::Command => &[Part::Other, Part::Value],
            Op::Commit => &[],
            Op::EditChildren => &[
                Part::View,
                Part::Many(&[Part::Count, Part::Count, Part::Ids]),
            ],
            Op::BackPlan => &[
                Part::Other,
                Part::Many(&[Part::Other, Part::Other, Part::Kind, Part::Name]),
            ],
        }
    }
}

impl PartialEq<Tag> for u8 {
    fn eq(&self, other: &Tag) -> bool {
        *self == *other as u8
    }
}

impl PartialEq<Op> for u8 {
    fn eq(&self, other: &Op) -> bool {
        *self == *other as u8
    }
}
