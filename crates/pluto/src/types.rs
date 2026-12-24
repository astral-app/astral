use std::collections::HashMap;

use crate::strings::StrId;

pub const MAX_TYPED_RETURNS: usize = 3;
pub const TDN_NOINFO: i8 = -1;
pub const TDN_LIMIT: i8 = 127;
const MAX_TYPE_DESCS: usize = 3;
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
    pub descs: [TypeDesc; MAX_TYPE_DESCS],
}

impl TypeHint {
    pub fn clear(&mut self) {
        for desc in &mut self.descs {
            desc.ty = ValType::None;
        }
    }

    pub fn empty(&self) -> bool {
        self.descs[0].ty == ValType::None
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

    /// The record this is, when it can be nothing else but nil.
    pub fn record(&self) -> Option<StrId> {
        let mut kinds = self
            .descs
            .iter()
            .filter(|desc| !matches!(desc.ty, ValType::None | ValType::Null | ValType::Nil));
        let only = kinds.next()?;

        if kinds.next().is_some() {
            return None;
        }

        only.record
    }

    pub fn to_primitive(&self) -> ValType {
        if self.descs[1].ty == ValType::None {
            self.descs[0].ty
        } else {
            ValType::Any
        }
    }

    pub fn erase(&mut self, ty: ValType) {
        let Some(target) = self.descs.iter().position(|desc| desc.ty == ty) else {
            return;
        };

        let mut index = target;

        while index != MAX_TYPE_DESCS - 1 {
            self.descs[index] = self.descs[index + 1].clone();
            index += 1;
        }

        self.descs[index].ty = ValType::None;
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
        let known = hint.descs.iter().filter(|desc| desc.ty != ValType::None);
        let inner = known.flat_map(|desc| {
            let returned = desc.returns.iter().flatten();
            desc.hints.iter().chain(&desc.params).chain(returned)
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

        other
            .descs
            .iter()
            .all(|desc| desc.ty == ValType::None || self.is_compatible_with_desc(hint, desc))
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

        if self.contains(hint, &td) {
            return;
        }

        match td.ty {
            ValType::Int | ValType::Flt => {
                if hint.contains_type(ValType::Number) {
                    return;
                }

                let other = if td.ty == ValType::Int {
                    ValType::Flt
                } else {
                    ValType::Int
                };

                if let Some(desc) = hint.descs.iter_mut().find(|desc| desc.ty == other) {
                    *desc = TypeDesc::new(ValType::Number);
                    return;
                }
            }
            ValType::Number => {
                if let Some(desc) = hint
                    .descs
                    .iter_mut()
                    .find(|desc| desc.ty == ValType::Int || desc.ty == ValType::Flt)
                {
                    *desc = TypeDesc::new(ValType::Number);
                    return;
                }
            }
            _ => {}
        }

        if let Some(desc) = hint.descs.iter_mut().find(|desc| desc.ty == ValType::None) {
            *desc = td;
            return;
        }

        let nullable = hint.is_nullable();
        hint.clear();
        self.emplace(hint, TypeDesc::new(ValType::Any));

        if nullable {
            self.emplace(hint, TypeDesc::new(ValType::Null));
        }
    }

    pub fn emplace_type(&self, hint: &mut TypeHint, ty: ValType) {
        self.emplace(hint, TypeDesc::new(ty));
    }

    pub fn merge(&self, hint: &mut TypeHint, other: &TypeHint) {
        if other.empty() {
            hint.clear();
        }

        for desc in &other.descs {
            if desc.ty != ValType::None {
                let desc = if desc.ty == ValType::Null {
                    TypeDesc::new(ValType::Nil)
                } else {
                    desc.clone()
                };

                self.emplace(hint, desc);
            }
        }
    }

    pub fn merge_into(&mut self, target: HintId, other: &TypeHint) {
        let mut hint = self.hints[target].clone();
        self.merge(&mut hint, other);
        self.set(target, hint);
    }
}
