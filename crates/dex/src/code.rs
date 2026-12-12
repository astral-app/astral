use std::collections::BTreeMap;

use crate::{Code, FieldRef, Handler, MethodRef, Try, Word, parameter_words};

const MOVE_RESULT: u8 = 0x0a;
const MOVE_RESULT_WIDE: u8 = 0x0b;
const MOVE_RESULT_OBJECT: u8 = 0x0c;
const MOVE_EXCEPTION: u8 = 0x0d;
const RETURN_VOID: u8 = 0x0e;
const RETURN: u8 = 0x0f;
const RETURN_WIDE: u8 = 0x10;
const RETURN_OBJECT: u8 = 0x11;
const CONST_4: u8 = 0x12;
const CONST_16: u8 = 0x13;
const CONST_STRING: u8 = 0x1a;
const CONST_CLASS: u8 = 0x1c;
const CHECK_CAST: u8 = 0x1f;
const ARRAY_LENGTH: u8 = 0x21;
const NEW_INSTANCE: u8 = 0x22;
const NEW_ARRAY: u8 = 0x23;
const THROW: u8 = 0x27;
const GOTO_16: u8 = 0x29;
const IF_GE: u8 = 0x35;
const IF_EQZ: u8 = 0x38;
const IF_NEZ: u8 = 0x39;
const AGET_OBJECT: u8 = 0x46;
const APUT_OBJECT: u8 = 0x4d;
const SGET_OBJECT: u8 = 0x62;
const INVOKE_STATIC_RANGE: u8 = 0x77;
const ADD_INT: u8 = 0x90;
const SUB_INT: u8 = 0x91;
const ADD_INT_LIT8: u8 = 0xd8;

#[derive(Clone, Copy)]
pub enum Invoke {
    Virtual = 0x6e,
    Super = 0x6f,
    Direct = 0x70,
    Static = 0x71,
    Interface = 0x72,
}

#[derive(Clone, Copy)]
pub enum Kind {
    Int = 0,
    Wide = 1,
    Object = 2,
    Boolean = 3,
}

const IGET: u8 = 0x52;
const IPUT: u8 = 0x59;

struct Fixup {
    at: usize,
    origin: u32,
    label: &'static str,
}

struct Range {
    start: &'static str,
    end: &'static str,
    handler: &'static str,
    catches: Option<String>,
}

pub struct Assembler {
    registers: u16,
    outs: u16,
    words: Vec<Word>,
    labels: BTreeMap<&'static str, u32>,
    fixups: Vec<Fixup>,
    ranges: Vec<Range>,
}

fn nibbles(high: u8, low: u8) -> u8 {
    (high << 4) | (low & 0x0f)
}

fn unit(high: u8, opcode: u8) -> Word {
    Word::Raw((u16::from(high) << 8) | u16::from(opcode))
}

impl Assembler {
    pub fn new(registers: u16) -> Self {
        Self {
            registers,
            outs: 0,
            words: Vec::new(),
            labels: BTreeMap::new(),
            fixups: Vec::new(),
            ranges: Vec::new(),
        }
    }

    fn position(&self) -> u32 {
        self.words.len() as u32
    }

    pub fn label(&mut self, name: &'static str) -> &mut Self {
        let position = self.position();
        self.labels.insert(name, position);
        self
    }

    pub fn catching(
        &mut self,
        start: &'static str,
        end: &'static str,
        handler: &'static str,
        catches: Option<&str>,
    ) -> &mut Self {
        self.ranges.push(Range {
            start,
            end,
            handler,
            catches: catches.map(str::to_owned),
        });
        self
    }

    fn single(&mut self, opcode: u8, register: u8) -> &mut Self {
        self.words.push(unit(register, opcode));
        self
    }

    fn with_reference(&mut self, opcode: u8, register: u8, reference: Word) -> &mut Self {
        self.words.push(unit(register, opcode));
        self.words.push(reference);
        self
    }

    pub fn invoke(&mut self, kind: Invoke, method: MethodRef, arguments: &[u8]) -> &mut Self {
        let receiver = u16::from(!matches!(kind, Invoke::Static));
        let expected = parameter_words(&method.proto) + receiver;
        assert_eq!(
            expected as usize,
            arguments.len(),
            "{} argument registers",
            method.name
        );
        assert!(arguments.len() <= 5, "{} needs invoke/range", method.name);
        self.outs = self.outs.max(expected);
        let register = |index: usize| arguments.get(index).copied().unwrap_or_default();
        let count = arguments.len() as u8;
        self.words
            .push(unit(nibbles(count, register(4)), kind as u8));
        self.words.push(Word::Method(method));
        self.words.push(Word::Raw(
            u16::from(nibbles(register(3), register(2))) << 8
                | u16::from(nibbles(register(1), register(0))),
        ));
        self
    }

    pub fn invoke_static_range(&mut self, method: MethodRef, first: u16) -> &mut Self {
        let count = parameter_words(&method.proto);
        self.outs = self.outs.max(count);
        self.words.push(unit(count as u8, INVOKE_STATIC_RANGE));
        self.words.push(Word::Method(method));
        self.words.push(Word::Raw(first));
        self
    }

    pub fn move_result(&mut self, register: u8) -> &mut Self {
        self.single(MOVE_RESULT, register)
    }

    pub fn move_result_wide(&mut self, register: u8) -> &mut Self {
        self.single(MOVE_RESULT_WIDE, register)
    }

    pub fn move_result_object(&mut self, register: u8) -> &mut Self {
        self.single(MOVE_RESULT_OBJECT, register)
    }

    pub fn move_exception(&mut self, register: u8) -> &mut Self {
        self.single(MOVE_EXCEPTION, register)
    }

    pub fn return_void(&mut self) -> &mut Self {
        self.single(RETURN_VOID, 0)
    }

    pub fn return_value(&mut self, register: u8) -> &mut Self {
        self.single(RETURN, register)
    }

    pub fn return_wide(&mut self, register: u8) -> &mut Self {
        self.single(RETURN_WIDE, register)
    }

    pub fn return_object(&mut self, register: u8) -> &mut Self {
        self.single(RETURN_OBJECT, register)
    }

    pub fn throw(&mut self, register: u8) -> &mut Self {
        self.single(THROW, register)
    }

    pub fn const4(&mut self, register: u8, value: i8) -> &mut Self {
        assert!((-8..8).contains(&value));
        self.single(CONST_4, nibbles(value as u8 & 0x0f, register))
    }

    pub fn const16(&mut self, register: u8, value: i16) -> &mut Self {
        self.words.push(unit(register, CONST_16));
        self.words.push(Word::Raw(value as u16));
        self
    }

    pub fn const_string(&mut self, register: u8, value: &str) -> &mut Self {
        self.with_reference(CONST_STRING, register, Word::String(value.to_owned()))
    }

    pub fn const_class(&mut self, register: u8, descriptor: &str) -> &mut Self {
        self.with_reference(CONST_CLASS, register, Word::Type(descriptor.to_owned()))
    }

    pub fn check_cast(&mut self, register: u8, descriptor: &str) -> &mut Self {
        self.with_reference(CHECK_CAST, register, Word::Type(descriptor.to_owned()))
    }

    pub fn new_instance(&mut self, register: u8, descriptor: &str) -> &mut Self {
        self.with_reference(NEW_INSTANCE, register, Word::Type(descriptor.to_owned()))
    }

    pub fn new_array(&mut self, register: u8, size: u8, descriptor: &str) -> &mut Self {
        self.words.push(unit(nibbles(size, register), NEW_ARRAY));
        self.words.push(Word::Type(descriptor.to_owned()));
        self
    }

    pub fn array_length(&mut self, register: u8, array: u8) -> &mut Self {
        self.single(ARRAY_LENGTH, nibbles(array, register))
    }

    fn three(&mut self, opcode: u8, first: u8, second: u8, third: u8) -> &mut Self {
        self.words.push(unit(first, opcode));
        self.words
            .push(Word::Raw((u16::from(third) << 8) | u16::from(second)));
        self
    }

    pub fn aget_object(&mut self, register: u8, array: u8, index: u8) -> &mut Self {
        self.three(AGET_OBJECT, register, array, index)
    }

    pub fn aput_object(&mut self, value: u8, array: u8, index: u8) -> &mut Self {
        self.three(APUT_OBJECT, value, array, index)
    }

    pub fn add_int(&mut self, register: u8, left: u8, right: u8) -> &mut Self {
        self.three(ADD_INT, register, left, right)
    }

    pub fn sub_int(&mut self, register: u8, left: u8, right: u8) -> &mut Self {
        self.three(SUB_INT, register, left, right)
    }

    pub fn add_int_lit8(&mut self, register: u8, source: u8, value: i8) -> &mut Self {
        self.three(ADD_INT_LIT8, register, source, value as u8)
    }

    pub fn iget(&mut self, kind: Kind, register: u8, object: u8, field: FieldRef) -> &mut Self {
        self.words
            .push(unit(nibbles(object, register), IGET + kind as u8));
        self.words.push(Word::Field(field));
        self
    }

    pub fn iput(&mut self, kind: Kind, value: u8, object: u8, field: FieldRef) -> &mut Self {
        self.words
            .push(unit(nibbles(object, value), IPUT + kind as u8));
        self.words.push(Word::Field(field));
        self
    }

    pub fn sget_object(&mut self, register: u8, field: FieldRef) -> &mut Self {
        self.with_reference(SGET_OBJECT, register, Word::Field(field))
    }

    fn branch(&mut self, first: Word, label: &'static str) -> &mut Self {
        let origin = self.position();
        self.words.push(first);
        self.fixups.push(Fixup {
            at: self.words.len(),
            origin,
            label,
        });
        self.words.push(Word::Raw(0));
        self
    }

    pub fn goto(&mut self, label: &'static str) -> &mut Self {
        self.branch(unit(0, GOTO_16), label)
    }

    pub fn if_eqz(&mut self, register: u8, label: &'static str) -> &mut Self {
        self.branch(unit(register, IF_EQZ), label)
    }

    pub fn if_nez(&mut self, register: u8, label: &'static str) -> &mut Self {
        self.branch(unit(register, IF_NEZ), label)
    }

    pub fn if_ge(&mut self, left: u8, right: u8, label: &'static str) -> &mut Self {
        self.branch(unit(nibbles(right, left), IF_GE), label)
    }

    fn label_at(&self, name: &'static str) -> u32 {
        *self
            .labels
            .get(name)
            .unwrap_or_else(|| panic!("undefined label {name}"))
    }

    pub fn finish(&mut self) -> Code {
        let mut words = std::mem::take(&mut self.words);

        for fixup in &self.fixups {
            let target = i64::from(self.label_at(fixup.label)) - i64::from(fixup.origin);
            words[fixup.at] = Word::Raw(i16::try_from(target).expect("branch distance") as u16);
        }

        let mut tries: Vec<Try> = Vec::new();

        for range in &self.ranges {
            let start = self.label_at(range.start);
            let count = (self.label_at(range.end) - start) as u16;

            let handler = Handler {
                catches: range.catches.clone(),
                address: self.label_at(range.handler),
            };

            match tries
                .iter_mut()
                .find(|entry| entry.start == start && entry.count == count)
            {
                Some(entry) => entry.handlers.push(handler),
                None => tries.push(Try {
                    start,
                    count,
                    handlers: vec![handler],
                }),
            }
        }

        tries.sort_by_key(|entry| entry.start);

        Code {
            registers: self.registers,
            outs: self.outs,
            words,
            tries,
        }
    }
}
