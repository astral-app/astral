pub mod code;

use std::collections::{BTreeMap, BTreeSet};

use sha1::{Digest, Sha1};

const MAGIC: &[u8; 8] = b"dex\n039\0";
const HEADER_SIZE: u32 = 0x70;
const ENDIAN_CONSTANT: u32 = 0x1234_5678;
const NO_INDEX: u32 = 0xffff_ffff;
const ACC_CONSTRUCTOR: u32 = 0x1_0000;
const ACC_STATIC: u32 = 0x8;
const ACC_PRIVATE: u32 = 0x2;
const ADLER_MODULUS: u32 = 65521;

const MAP_HEADER: u16 = 0x0000;
const MAP_STRING_ID: u16 = 0x0001;
const MAP_TYPE_ID: u16 = 0x0002;
const MAP_PROTO_ID: u16 = 0x0003;
const MAP_FIELD_ID: u16 = 0x0004;
const MAP_METHOD_ID: u16 = 0x0005;
const MAP_CLASS_DEF: u16 = 0x0006;
const MAP_LIST: u16 = 0x1000;
const MAP_TYPE_LIST: u16 = 0x1001;
const MAP_CLASS_DATA: u16 = 0x2000;
const MAP_CODE: u16 = 0x2001;
const MAP_STRING_DATA: u16 = 0x2002;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Proto {
    pub returns: String,
    pub parameters: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FieldRef {
    pub class: String,
    pub name: String,
    pub descriptor: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MethodRef {
    pub class: String,
    pub name: String,
    pub proto: Proto,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Word {
    Raw(u16),
    String(String),
    Type(String),
    Field(FieldRef),
    Method(MethodRef),
}

#[derive(Clone, Debug)]
pub struct Handler {
    pub catches: Option<String>,
    pub address: u32,
}

#[derive(Clone, Debug)]
pub struct Try {
    pub start: u32,
    pub count: u16,
    pub handlers: Vec<Handler>,
}

#[derive(Clone, Debug)]
pub struct Code {
    pub registers: u16,
    pub outs: u16,
    pub words: Vec<Word>,
    pub tries: Vec<Try>,
}

#[derive(Clone, Debug)]
pub struct Method {
    pub name: String,
    pub proto: Proto,
    pub access: u32,
    pub code: Option<Code>,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    pub descriptor: String,
    pub access: u32,
}

#[derive(Clone, Debug)]
pub struct Class {
    pub descriptor: String,
    pub access: u32,
    pub superclass: String,
    pub interfaces: Vec<String>,
    pub fields: Vec<Field>,
    pub methods: Vec<Method>,
}

pub fn proto(returns: &str, parameters: &[&str]) -> Proto {
    Proto {
        returns: returns.to_owned(),
        parameters: parameters.iter().map(|value| (*value).to_owned()).collect(),
    }
}

pub fn method(class: &str, name: &str, proto: Proto) -> MethodRef {
    MethodRef {
        class: class.to_owned(),
        name: name.to_owned(),
        proto,
    }
}

pub fn field(class: &str, name: &str, descriptor: &str) -> FieldRef {
    FieldRef {
        class: class.to_owned(),
        name: name.to_owned(),
        descriptor: descriptor.to_owned(),
    }
}

fn shorty_char(descriptor: &str) -> char {
    match descriptor.as_bytes().first() {
        Some(b'L' | b'[') => 'L',
        Some(byte) => *byte as char,
        None => 'V',
    }
}

pub fn shorty(proto: &Proto) -> String {
    std::iter::once(&proto.returns)
        .chain(&proto.parameters)
        .map(|descriptor| shorty_char(descriptor))
        .collect()
}

pub fn parameter_words(proto: &Proto) -> u16 {
    proto
        .parameters
        .iter()
        .map(|descriptor| {
            if matches!(descriptor.as_str(), "J" | "D") {
                2
            } else {
                1
            }
        })
        .sum()
}

fn is_direct(method: &Method) -> bool {
    method.access & (ACC_STATIC | ACC_PRIVATE | ACC_CONSTRUCTOR) != 0
}

fn is_static(method: &Method) -> bool {
    method.access & ACC_STATIC != 0
}

#[derive(Default)]
struct Pools {
    strings: BTreeSet<String>,
    types: BTreeSet<String>,
    protos: BTreeSet<Proto>,
    fields: BTreeSet<FieldRef>,
    methods: BTreeSet<MethodRef>,
}

impl Pools {
    fn add_type(&mut self, descriptor: &str) {
        self.strings.insert(descriptor.to_owned());
        self.types.insert(descriptor.to_owned());
    }

    fn add_proto(&mut self, proto: &Proto) {
        self.strings.insert(shorty(proto));
        self.add_type(&proto.returns);

        for parameter in &proto.parameters {
            self.add_type(parameter);
        }

        self.protos.insert(proto.clone());
    }

    fn add_field(&mut self, field: &FieldRef) {
        self.add_type(&field.class);
        self.add_type(&field.descriptor);
        self.strings.insert(field.name.clone());
        self.fields.insert(field.clone());
    }

    fn add_method(&mut self, method: &MethodRef) {
        self.add_type(&method.class);
        self.strings.insert(method.name.clone());
        self.add_proto(&method.proto);
        self.methods.insert(method.clone());
    }

    fn add_word(&mut self, word: &Word) {
        match word {
            Word::Raw(_) => {}
            Word::String(value) => {
                self.strings.insert(value.clone());
            }
            Word::Type(descriptor) => self.add_type(descriptor),
            Word::Field(field) => self.add_field(field),
            Word::Method(method) => self.add_method(method),
        }
    }

    fn collect(classes: &[Class]) -> Self {
        let mut pools = Self::default();

        for class in classes {
            pools.add_type(&class.descriptor);
            pools.add_type(&class.superclass);

            for interface in &class.interfaces {
                pools.add_type(interface);
            }

            for field in &class.fields {
                pools.add_field(&FieldRef {
                    class: class.descriptor.clone(),
                    name: field.name.clone(),
                    descriptor: field.descriptor.clone(),
                });
            }

            for method in &class.methods {
                pools.add_method(&MethodRef {
                    class: class.descriptor.clone(),
                    name: method.name.clone(),
                    proto: method.proto.clone(),
                });

                if let Some(code) = &method.code {
                    for word in &code.words {
                        pools.add_word(word);
                    }

                    for handler in code.tries.iter().flat_map(|entry| &entry.handlers) {
                        if let Some(caught) = &handler.catches {
                            pools.add_type(caught);
                        }
                    }
                }
            }
        }

        pools
    }
}

struct Indexes {
    strings: BTreeMap<String, u32>,
    types: BTreeMap<String, u32>,
    protos: BTreeMap<Proto, u32>,
    fields: BTreeMap<FieldRef, u32>,
    methods: BTreeMap<MethodRef, u32>,
    type_order: Vec<String>,
    proto_order: Vec<Proto>,
    field_order: Vec<FieldRef>,
    method_order: Vec<MethodRef>,
    string_order: Vec<String>,
}

fn ranked<T: Clone + Ord>(items: Vec<T>) -> BTreeMap<T, u32> {
    items
        .into_iter()
        .enumerate()
        .map(|(index, item)| (item, index as u32))
        .collect()
}

impl Indexes {
    fn build(pools: Pools) -> Result<Self, String> {
        if let Some(text) = pools.strings.iter().find(|text| !text.is_ascii()) {
            return Err(format!("dex strings must be ASCII: {text:?}"));
        }

        let string_order: Vec<String> = pools.strings.into_iter().collect();
        let strings = ranked(string_order.clone());
        let mut type_order: Vec<String> = pools.types.into_iter().collect();
        type_order.sort_by_key(|descriptor| strings[descriptor]);
        let types = ranked(type_order.clone());
        let type_key = |descriptor: &String| types[descriptor];
        let mut proto_order: Vec<Proto> = pools.protos.into_iter().collect();
        proto_order.sort_by_key(|proto| {
            (
                type_key(&proto.returns),
                proto.parameters.iter().map(type_key).collect::<Vec<_>>(),
            )
        });
        let protos = ranked(proto_order.clone());
        let mut field_order: Vec<FieldRef> = pools.fields.into_iter().collect();
        field_order.sort_by_key(|field| {
            (
                type_key(&field.class),
                strings[&field.name],
                type_key(&field.descriptor),
            )
        });
        let fields = ranked(field_order.clone());
        let mut method_order: Vec<MethodRef> = pools.methods.into_iter().collect();
        method_order.sort_by_key(|method| {
            (
                type_key(&method.class),
                strings[&method.name],
                protos[&method.proto],
            )
        });
        let methods = ranked(method_order.clone());
        Ok(Self {
            strings,
            types,
            protos,
            fields,
            methods,
            type_order,
            proto_order,
            field_order,
            method_order,
            string_order,
        })
    }

    fn word(&self, word: &Word) -> Result<u16, String> {
        let index = match word {
            Word::Raw(value) => return Ok(*value),
            Word::String(value) => self.strings[value],
            Word::Type(value) => self.types[value],
            Word::Field(value) => self.fields[value],
            Word::Method(value) => self.methods[value],
        };

        u16::try_from(index).map_err(|_| format!("dex index {index} needs a jumbo instruction"))
    }
}

fn uleb(output: &mut Vec<u8>, mut value: u32) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;

        if value == 0 {
            output.push(byte);
            return;
        }

        output.push(byte | 0x80);
    }
}

fn sleb(output: &mut Vec<u8>, mut value: i32) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        let done = (value == 0 && byte & 0x40 == 0) || (value == -1 && byte & 0x40 != 0);

        if done {
            output.push(byte);
            return;
        }

        output.push(byte | 0x80);
    }
}

fn put_u16(output: &mut Vec<u8>, value: u16) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn put_u32(output: &mut Vec<u8>, value: u32) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn align4(output: &mut Vec<u8>) {
    while !output.len().is_multiple_of(4) {
        output.push(0);
    }
}

fn set_u32(output: &mut [u8], at: usize, value: u32) {
    output[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn offset(output: &[u8]) -> u32 {
    output.len() as u32
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut low, mut high) = (1u32, 0u32);

    for byte in bytes {
        low = (low + u32::from(*byte)) % ADLER_MODULUS;
        high = (high + low) % ADLER_MODULUS;
    }

    (high << 16) | low
}

fn code_item(output: &mut Vec<u8>, code: &Code, ins: u16, indexes: &Indexes) -> Result<(), String> {
    put_u16(output, code.registers);
    put_u16(output, ins);
    put_u16(output, code.outs);
    put_u16(output, code.tries.len() as u16);
    put_u32(output, 0);
    put_u32(output, code.words.len() as u32);

    for word in &code.words {
        put_u16(output, indexes.word(word)?);
    }

    if code.tries.is_empty() {
        return Ok(());
    }

    if code.words.len() % 2 == 1 {
        put_u16(output, 0);
    }

    let mut handlers = Vec::new();
    uleb(&mut handlers, code.tries.len() as u32);
    let mut handler_offsets = Vec::new();

    for entry in &code.tries {
        handler_offsets.push(handlers.len() as u16);
        let typed: Vec<&Handler> = entry
            .handlers
            .iter()
            .filter(|handler| handler.catches.is_some())
            .collect();
        let catch_all = entry
            .handlers
            .iter()
            .find(|handler| handler.catches.is_none());
        let size = typed.len() as i32;
        sleb(
            &mut handlers,
            if catch_all.is_some() { -size } else { size },
        );

        for handler in typed {
            let caught = handler
                .catches
                .as_ref()
                .map(|name| indexes.types[name])
                .unwrap_or_default();
            uleb(&mut handlers, caught);
            uleb(&mut handlers, handler.address);
        }

        if let Some(handler) = catch_all {
            uleb(&mut handlers, handler.address);
        }
    }

    for (entry, handler_offset) in code.tries.iter().zip(handler_offsets) {
        put_u32(output, entry.start);
        put_u16(output, entry.count);
        put_u16(output, handler_offset);
    }

    output.extend_from_slice(&handlers);
    Ok(())
}

fn type_list_key(types: &[String]) -> Vec<String> {
    types.to_vec()
}

struct MapItem {
    kind: u16,
    size: u32,
    offset: u32,
}

pub fn write(classes: &[Class]) -> Result<Vec<u8>, String> {
    let indexes = Indexes::build(Pools::collect(classes))?;
    let string_count = indexes.string_order.len() as u32;
    let type_count = indexes.type_order.len() as u32;
    let proto_count = indexes.proto_order.len() as u32;
    let field_count = indexes.field_order.len() as u32;
    let method_count = indexes.method_order.len() as u32;
    let class_count = classes.len() as u32;
    let string_ids_offset = HEADER_SIZE;
    let type_ids_offset = string_ids_offset + 4 * string_count;
    let proto_ids_offset = type_ids_offset + 4 * type_count;
    let field_ids_offset = proto_ids_offset + 12 * proto_count;
    let method_ids_offset = field_ids_offset + 8 * field_count;
    let class_defs_offset = method_ids_offset + 8 * method_count;
    let data_offset = class_defs_offset + 32 * class_count;

    let mut output = vec![0u8; data_offset as usize];
    let mut map = vec![
        MapItem {
            kind: MAP_HEADER,
            size: 1,
            offset: 0,
        },
        MapItem {
            kind: MAP_STRING_ID,
            size: string_count,
            offset: string_ids_offset,
        },
        MapItem {
            kind: MAP_TYPE_ID,
            size: type_count,
            offset: type_ids_offset,
        },
        MapItem {
            kind: MAP_PROTO_ID,
            size: proto_count,
            offset: proto_ids_offset,
        },
        MapItem {
            kind: MAP_FIELD_ID,
            size: field_count,
            offset: field_ids_offset,
        },
        MapItem {
            kind: MAP_METHOD_ID,
            size: method_count,
            offset: method_ids_offset,
        },
        MapItem {
            kind: MAP_CLASS_DEF,
            size: class_count,
            offset: class_defs_offset,
        },
    ];
    map.retain(|item| item.size > 0);

    let mut lists: Vec<Vec<String>> = indexes
        .proto_order
        .iter()
        .map(|proto| proto.parameters.clone())
        .chain(classes.iter().map(|class| class.interfaces.clone()))
        .filter(|list| !list.is_empty())
        .map(|list| type_list_key(&list))
        .collect();
    lists.sort_by_key(|list| {
        list.iter()
            .map(|name| indexes.types[name])
            .collect::<Vec<_>>()
    });
    lists.dedup();
    let mut list_offsets = BTreeMap::new();

    if !lists.is_empty() {
        align4(&mut output);
        map.push(MapItem {
            kind: MAP_TYPE_LIST,
            size: lists.len() as u32,
            offset: offset(&output),
        });

        for list in &lists {
            align4(&mut output);
            list_offsets.insert(list.clone(), offset(&output));
            put_u32(&mut output, list.len() as u32);

            for name in list {
                put_u16(&mut output, indexes.types[name] as u16);
            }
        }
    }

    let mut code_offsets: BTreeMap<MethodRef, u32> = BTreeMap::new();
    let coded: Vec<(MethodRef, &Method)> = classes
        .iter()
        .flat_map(|class| {
            class
                .methods
                .iter()
                .filter(|method| method.code.is_some())
                .map(move |method| {
                    (
                        MethodRef {
                            class: class.descriptor.clone(),
                            name: method.name.clone(),
                            proto: method.proto.clone(),
                        },
                        method,
                    )
                })
        })
        .collect();

    if !coded.is_empty() {
        align4(&mut output);
        map.push(MapItem {
            kind: MAP_CODE,
            size: coded.len() as u32,
            offset: offset(&output),
        });

        for (reference, method) in &coded {
            align4(&mut output);
            code_offsets.insert(reference.clone(), offset(&output));
            let receiver = u16::from(!is_static(method));
            let ins = parameter_words(&method.proto) + receiver;

            if let Some(code) = &method.code {
                code_item(&mut output, code, ins, &indexes)?;
            }
        }
    }

    let mut string_offsets = Vec::new();
    map.push(MapItem {
        kind: MAP_STRING_DATA,
        size: string_count,
        offset: offset(&output),
    });

    for text in &indexes.string_order {
        string_offsets.push(offset(&output));
        uleb(&mut output, text.len() as u32);
        output.extend_from_slice(text.as_bytes());
        output.push(0);
    }

    let mut class_data_offsets = Vec::new();
    map.push(MapItem {
        kind: MAP_CLASS_DATA,
        size: class_count,
        offset: offset(&output),
    });

    for class in classes {
        class_data_offsets.push(offset(&output));

        let field_index = |field: &Field| {
            indexes.fields[&FieldRef {
                class: class.descriptor.clone(),
                name: field.name.clone(),
                descriptor: field.descriptor.clone(),
            }]
        };

        let method_reference = |method: &Method| MethodRef {
            class: class.descriptor.clone(),
            name: method.name.clone(),
            proto: method.proto.clone(),
        };

        let mut statics: Vec<&Field> = class
            .fields
            .iter()
            .filter(|field| field.access & ACC_STATIC != 0)
            .collect();
        let mut instance: Vec<&Field> = class
            .fields
            .iter()
            .filter(|field| field.access & ACC_STATIC == 0)
            .collect();
        let mut direct: Vec<&Method> = class
            .methods
            .iter()
            .filter(|method| is_direct(method))
            .collect();
        let mut virtuals: Vec<&Method> = class
            .methods
            .iter()
            .filter(|method| !is_direct(method))
            .collect();
        statics.sort_by_key(|field| field_index(field));
        instance.sort_by_key(|field| field_index(field));
        direct.sort_by_key(|method| indexes.methods[&method_reference(method)]);
        virtuals.sort_by_key(|method| indexes.methods[&method_reference(method)]);

        for count in [statics.len(), instance.len(), direct.len(), virtuals.len()] {
            uleb(&mut output, count as u32);
        }

        for group in [&statics, &instance] {
            let mut previous = 0;

            for field in group.iter() {
                let index = field_index(field);
                uleb(&mut output, index - previous);
                uleb(&mut output, field.access);
                previous = index;
            }
        }

        for group in [&direct, &virtuals] {
            let mut previous = 0;

            for method in group.iter() {
                let reference = method_reference(method);
                let index = indexes.methods[&reference];
                uleb(&mut output, index - previous);
                uleb(&mut output, method.access);
                uleb(
                    &mut output,
                    code_offsets.get(&reference).copied().unwrap_or_default(),
                );
                previous = index;
            }
        }
    }

    align4(&mut output);
    let map_offset = offset(&output);
    map.push(MapItem {
        kind: MAP_LIST,
        size: 1,
        offset: map_offset,
    });
    put_u32(&mut output, map.len() as u32);

    for item in &map {
        put_u16(&mut output, item.kind);
        put_u16(&mut output, 0);
        put_u32(&mut output, item.size);
        put_u32(&mut output, item.offset);
    }

    for (index, string_offset) in string_offsets.iter().enumerate() {
        set_u32(
            &mut output,
            string_ids_offset as usize + 4 * index,
            *string_offset,
        );
    }

    for (index, descriptor) in indexes.type_order.iter().enumerate() {
        set_u32(
            &mut output,
            type_ids_offset as usize + 4 * index,
            indexes.strings[descriptor],
        );
    }

    for (index, proto) in indexes.proto_order.iter().enumerate() {
        let at = proto_ids_offset as usize + 12 * index;
        set_u32(&mut output, at, indexes.strings[&shorty(proto)]);
        set_u32(&mut output, at + 4, indexes.types[&proto.returns]);
        let parameters = list_offsets
            .get(&proto.parameters)
            .copied()
            .unwrap_or_default();
        set_u32(&mut output, at + 8, parameters);
    }

    for (index, field) in indexes.field_order.iter().enumerate() {
        let at = field_ids_offset as usize + 8 * index;
        output[at..at + 2].copy_from_slice(&(indexes.types[&field.class] as u16).to_le_bytes());
        output[at + 2..at + 4]
            .copy_from_slice(&(indexes.types[&field.descriptor] as u16).to_le_bytes());
        set_u32(&mut output, at + 4, indexes.strings[&field.name]);
    }

    for (index, method) in indexes.method_order.iter().enumerate() {
        let at = method_ids_offset as usize + 8 * index;
        output[at..at + 2].copy_from_slice(&(indexes.types[&method.class] as u16).to_le_bytes());
        output[at + 2..at + 4]
            .copy_from_slice(&(indexes.protos[&method.proto] as u16).to_le_bytes());
        set_u32(&mut output, at + 4, indexes.strings[&method.name]);
    }

    for (index, class) in classes.iter().enumerate() {
        let at = class_defs_offset as usize + 32 * index;
        set_u32(&mut output, at, indexes.types[&class.descriptor]);
        set_u32(&mut output, at + 4, class.access);
        set_u32(&mut output, at + 8, indexes.types[&class.superclass]);
        let interfaces = list_offsets
            .get(&class.interfaces)
            .copied()
            .unwrap_or_default();
        set_u32(&mut output, at + 12, interfaces);
        set_u32(&mut output, at + 16, NO_INDEX);
        set_u32(&mut output, at + 20, 0);
        set_u32(&mut output, at + 24, class_data_offsets[index]);
        set_u32(&mut output, at + 28, 0);
    }

    let file_size = offset(&output);
    output[0..8].copy_from_slice(MAGIC);
    set_u32(&mut output, 32, file_size);
    set_u32(&mut output, 36, HEADER_SIZE);
    set_u32(&mut output, 40, ENDIAN_CONSTANT);
    set_u32(&mut output, 52, map_offset);

    for (at, (size, start)) in [
        (string_count, string_ids_offset),
        (type_count, type_ids_offset),
        (proto_count, proto_ids_offset),
        (field_count, field_ids_offset),
        (method_count, method_ids_offset),
        (class_count, class_defs_offset),
        (file_size - data_offset, data_offset),
    ]
    .into_iter()
    .enumerate()
    {
        let field_at = 56 + 8 * at;
        set_u32(&mut output, field_at, size);
        set_u32(&mut output, field_at + 4, if size == 0 { 0 } else { start });
    }

    let signature = Sha1::digest(&output[32..]);
    output[12..32].copy_from_slice(&signature);
    let checksum = adler32(&output[12..]);
    set_u32(&mut output, 8, checksum);
    Ok(output)
}
