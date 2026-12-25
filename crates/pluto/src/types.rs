use std::collections::HashMap;

use crate::strings::StrId;

pub const MAX_TYPED_RETURNS: usize = 3;
pub const TDN_NOINFO: i8 = -1;
pub const TDN_LIMIT: i8 = 127;

/// More alternatives than this in code that names no types mean that anything goes.
const MOST_INFERRED: usize = 3;

const MOST_DECLARED: usize = 16;
const MOST_CHOICES: usize = 256;
const DEEPEST_TYPE: usize = 64;
const LARGEST_TYPE: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum ValType {
    #[default]
    None = 0,
    Any,
    Null,
    Nil,
    Number,
    Int,
    Flt,
    Bool,
    Str,
    Table,
    Func,
    Userdata,
}

pub type HintId = usize;

#[derive(Clone, Debug, Default)]
pub struct TypeDesc {
    pub ty: ValType,
    pub nparam: i8,
    pub nret: i8,
    pub nodiscard: bool,
    pub vararg: bool,
    pub returns: [Option<HintId>; MAX_TYPED_RETURNS],
    pub params: Vec<HintId>,
    pub pnames: Vec<Option<StrId>>,
    pub names: Vec<StrId>,
    pub hints: Vec<HintId>,
    pub record: Option<StrId>,
    /// What a list holds.
    pub item: Option<HintId>,
    /// The only texts that fit, when not every text does.
    pub choices: Vec<StrId>,
}

impl TypeDesc {
    pub fn new(ty: ValType) -> Self {
        TypeDesc {
            ty,
            nparam: TDN_NOINFO,
            nret: TDN_NOINFO,
            ..TypeDesc::default()
        }
    }

    pub fn nfields(&self) -> i8 {
        self.nparam
    }

    pub fn set_nfields(&mut self, value: i8) {
        self.nparam = value;
    }
}

#[derive(Clone, Debug, Default)]
pub struct TypeHint {
    pub descs: Vec<TypeDesc>,
    /// The text itself, when a value is written on the spot.
    pub literal: Option<StrId>,
}

/// Whether two sets of texts have one in common; an empty set stands for every text.
fn share_a_choice(one: &[StrId], other: &[StrId]) -> bool {
    one.is_empty() || other.is_empty() || one.iter().any(|text| other.contains(text))
}

fn without_null(desc: &TypeDesc) -> TypeDesc {
    if desc.ty == ValType::Null {
        TypeDesc::new(ValType::Nil)
    } else {
        desc.clone()
    }
}

/// Adds the texts of `td` to those that `hint` allows already.
fn add_text(hint: &mut TypeHint, td: &TypeDesc) -> bool {
    if td.ty != ValType::Str {
        return false;
    }

    let Some(known) = hint.descs.iter_mut().find(|desc| desc.ty == ValType::Str) else {
        return false;
    };

    if known.choices.is_empty() || td.choices.is_empty() {
        known.choices.clear();
        return true;
    }

    for text in &td.choices {
        if !known.choices.contains(text) {
            known.choices.push(*text);
        }
    }

    if known.choices.len() > MOST_CHOICES {
        known.choices.clear();
    }

    true
}

/// Joins whole numbers and fractions to any number.
fn add_number(hint: &mut TypeHint, td: &TypeDesc) -> bool {
    let is_number = |ty| matches!(ty, ValType::Int | ValType::Flt | ValType::Number);

    if !is_number(td.ty) {
        return false;
    }

    match hint.descs.iter_mut().find(|desc| is_number(desc.ty)) {
        Some(known) => {
            *known = TypeDesc::new(ValType::Number);
            true
        }
        None => false,
    }
}

impl TypeHint {
    pub fn clear(&mut self) {
        self.descs.clear();
        self.literal = None;
    }

    pub fn empty(&self) -> bool {
        self.descs.is_empty()
    }

    pub fn contains_type(&self, ty: ValType) -> bool {
        self.descs.iter().any(|desc| desc.ty == ty)
    }

    pub fn is_nullable(&self) -> bool {
        self.contains_type(ValType::Null)
    }

    pub fn accepts_nothing(&self) -> bool {
        self.empty()
            || self.is_nullable()
            || self.contains_type(ValType::Nil)
            || self.contains_type(ValType::Any)
    }

    /// The one type this is besides nil.
    pub fn only(&self) -> Option<&TypeDesc> {
        let mut kinds = self
            .descs
            .iter()
            .filter(|desc| !matches!(desc.ty, ValType::Null | ValType::Nil));
        let only = kinds.next()?;

        kinds.next().is_none().then_some(only)
    }

    /// The record this is, when it can be nothing else but nil.
    pub fn record(&self) -> Option<StrId> {
        self.only()?.record
    }

    fn refuses_text(&self, text: StrId) -> bool {
        self.has_choices()
            && !self.contains_type(ValType::Any)
            && !self.descs.iter().any(|desc| desc.choices.contains(&text))
    }

    /// Whether only some texts fit.
    pub fn has_choices(&self) -> bool {
        self.descs.iter().any(|desc| !desc.choices.is_empty())
    }

    pub fn to_primitive(&self) -> ValType {
        match self.descs.as_slice() {
            [] => ValType::None,
            [only] => only.ty,
            _ => ValType::Any,
        }
    }

    pub fn erase(&mut self, ty: ValType) {
        if let Some(target) = self.descs.iter().position(|desc| desc.ty == ty) {
            self.descs.remove(target);
        }
    }
}

/// How far a type reaches through the types of its fields, parameters and results.
#[derive(Clone, Copy, Default)]
struct Extent {
    depth: usize,
    size: usize,
}

#[derive(Default)]
pub struct Types {
    pub hints: Vec<TypeHint>,
    extents: Vec<Extent>,
    pub records: HashMap<StrId, Vec<(StrId, HintId)>>,
}

impl Types {
    pub fn alloc(&mut self, hint: TypeHint) -> HintId {
        self.hints.push(TypeHint::default());
        self.extents.push(Extent::default());
        let id = self.hints.len() - 1;
        self.set(id, hint);
        id
    }

    /// Types that hold each other over many statements grow without end, so a huge one is only
    /// known by its kind.
    pub fn set(&mut self, id: HintId, mut hint: TypeHint) {
        hint.literal = None;
        let mut extent = self.extent(&hint);

        if extent.depth > DEEPEST_TYPE || extent.size > LARGEST_TYPE {
            for desc in hint.descs.iter_mut().filter(|desc| desc.record.is_none()) {
                *desc = TypeDesc::new(desc.ty);
            }

            extent = self.extent(&hint);
        }

        self.hints[id] = hint;
        self.extents[id] = extent;
    }

    fn extent(&self, hint: &TypeHint) -> Extent {
        let inner = hint.descs.iter().flat_map(|desc| {
            let returned = desc.returns.iter().flatten();
            let named = desc.hints.iter().chain(&desc.params);
            named.chain(returned).chain(&desc.item)
        });

        inner.fold(Extent { depth: 1, size: 1 }, |whole, id| {
            let part = self.extents[*id];

            Extent {
                depth: whole.depth.max(part.depth + 1),
                size: whole.size.saturating_add(part.size),
            }
        })
    }

    pub fn get(&self, id: HintId) -> &TypeHint {
        &self.hints[id]
    }

    pub fn contains(&self, hint: &TypeHint, td: &TypeDesc) -> bool {
        'alternatives: for desc in &hint.descs {
            if desc.ty != td.ty {
                continue;
            }

            if let Some(record) = desc.record {
                let fits = match td.record {
                    Some(other) => other == record,
                    None => self.fits_record(record, td),
                };

                if !fits {
                    continue;
                }
            } else if desc.ty == ValType::Str {
                if !share_a_choice(&desc.choices, &td.choices) {
                    continue;
                }
            } else if let Some(item) = desc.item {
                if !self.fits_list(item, td) {
                    continue;
                }
            } else if desc.ty == ValType::Table {
                if desc.nfields() != TDN_NOINFO
                    && td.nfields() != TDN_NOINFO
                    && td.nfields() != TDN_LIMIT
                {
                    for field in 0..desc.nfields() as usize {
                        let mut compatible = false;

                        for other in 0..td.nfields() as usize {
                            if desc.names[field] == td.names[other] {
                                compatible = self.is_compatible_with_hint(
                                    self.get(desc.hints[field]),
                                    self.get(td.hints[other]),
                                );
                                break;
                            }
                        }

                        if !compatible && !self.get(desc.hints[field]).contains_type(ValType::Null)
                        {
                            continue 'alternatives;
                        }
                    }
                }
            } else if desc.ty == ValType::Func {
                if (desc.nparam != TDN_NOINFO && desc.nparam != td.nparam) || desc.nret > td.nret {
                    continue;
                }

                if desc.nparam != TDN_NOINFO {
                    for index in 0..desc.nparam as usize {
                        if !self.is_compatible_with_hint(
                            self.get(desc.params[index]),
                            self.get(td.params[index]),
                        ) {
                            continue 'alternatives;
                        }
                    }
                }

                if desc.nret != TDN_NOINFO {
                    for index in 0..(desc.nret as usize).min(MAX_TYPED_RETURNS) {
                        let (Some(mine), Some(theirs)) = (desc.returns[index], td.returns[index])
                        else {
                            continue 'alternatives;
                        };

                        if !self.is_compatible_with_hint(self.get(mine), self.get(theirs)) {
                            continue 'alternatives;
                        }
                    }
                }
            }

            return true;
        }

        false
    }

    fn fits_list(&self, item: HintId, td: &TypeDesc) -> bool {
        match td.item {
            Some(other) => {
                let (declared, given) = (self.get(item), self.get(other));

                declared.empty() || given.empty() || self.is_compatible_with_hint(declared, given)
            }
            None => td.record.is_none() && matches!(td.nfields(), TDN_NOINFO | TDN_LIMIT | 0),
        }
    }

    fn fits_record(&self, record: StrId, td: &TypeDesc) -> bool {
        if td.nfields() == TDN_NOINFO || td.nfields() == TDN_LIMIT {
            return true;
        }

        self.records[&record].iter().all(|(name, hint)| {
            let declared = self.get(*hint);

            match td.names.iter().position(|given| given == name) {
                Some(index) => {
                    let given = self.get(td.hints[index]);
                    given.empty() || self.is_compatible_with_hint(declared, given)
                }
                None => declared.accepts_nothing(),
            }
        })
    }

    pub fn is_compatible_with_desc(&self, hint: &TypeHint, td: &TypeDesc) -> bool {
        self.contains(hint, td)
            || ((td.ty == ValType::Int || td.ty == ValType::Flt)
                && hint.contains_type(ValType::Number))
            || (td.ty == ValType::Nil && hint.is_nullable())
            || td.ty == ValType::Any
            || (td.ty != ValType::Null && hint.contains_type(ValType::Any))
    }

    pub fn is_compatible_with_hint(&self, hint: &TypeHint, other: &TypeHint) -> bool {
        if other.empty() {
            return hint.is_nullable();
        }

        if other.literal.is_some_and(|text| hint.refuses_text(text)) {
            return false;
        }

        other
            .descs
            .iter()
            .all(|desc| self.is_compatible_with_desc(hint, desc))
    }

    pub fn emplace(&self, hint: &mut TypeHint, td: TypeDesc) {
        if td.ty == ValType::Table
            && let Some(known) = hint
                .descs
                .iter_mut()
                .find(|desc| desc.ty == ValType::Table && desc.record != td.record)
        {
            *known = TypeDesc::new(ValType::Table);
            return;
        }

        self.add(hint, td, MOST_INFERRED);
    }

    /// Adds a type that is written in the code, which may stand beside others of its kind.
    pub fn declare(&self, hint: &mut TypeHint, td: TypeDesc) {
        self.add(hint, td, MOST_DECLARED);
    }

    fn add(&self, hint: &mut TypeHint, td: TypeDesc, most: usize) {
        if add_text(hint, &td) || self.contains(hint, &td) || add_number(hint, &td) {
            return;
        }

        if hint.descs.len() < most {
            hint.descs.push(td);
            return;
        }

        let nullable = hint.is_nullable();
        hint.clear();
        hint.descs.push(TypeDesc::new(ValType::Any));

        if nullable {
            hint.descs.push(TypeDesc::new(ValType::Null));
        }
    }

    pub fn emplace_type(&self, hint: &mut TypeHint, ty: ValType) {
        self.emplace(hint, TypeDesc::new(ty));
    }

    /// Adds what a name stands for to a type that is written in the code.
    pub fn declare_named(&self, hint: &mut TypeHint, named: &TypeHint) {
        for desc in &named.descs {
            self.declare(hint, without_null(desc));
        }
    }

    pub fn merge(&self, hint: &mut TypeHint, other: &TypeHint) {
        if other.empty() {
            hint.clear();
        }

        for desc in &other.descs {
            self.emplace(hint, without_null(desc));
        }
    }

    pub fn merge_into(&mut self, target: HintId, other: &TypeHint) {
        let mut hint = self.hints[target].clone();
        self.merge(&mut hint, other);
        self.set(target, hint);
    }
}
