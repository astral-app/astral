use std::collections::BTreeMap;

const ANDROID_NAMESPACE: &str = "http://schemas.android.com/apk/res/android";
const ANDROID_PREFIX: &str = "android";
const NO_INDEX: u32 = 0xffff_ffff;
const XML_CHUNK: u16 = 0x0003;
const STRING_POOL: u16 = 0x0001;
const RESOURCE_MAP: u16 = 0x0180;
const START_NAMESPACE: u16 = 0x0100;
const END_NAMESPACE: u16 = 0x0101;
const START_ELEMENT: u16 = 0x0102;
const END_ELEMENT: u16 = 0x0103;
const UTF8_FLAG: u32 = 0x100;
const TYPE_REFERENCE: u8 = 0x01;
const TYPE_STRING: u8 = 0x03;
const TYPE_INT_DEC: u8 = 0x10;
const TYPE_BOOLEAN: u8 = 0x12;
const NODE_HEADER: u16 = 16;
const ATTRIBUTE_SIZE: u16 = 20;

const ANDROID_ATTRIBUTES: [(&str, u32); 20] = [
    ("theme", 0x0101_0000),
    ("label", 0x0101_0001),
    ("icon", 0x0101_0002),
    ("name", 0x0101_0003),
    ("hasCode", 0x0101_000c),
    ("enabled", 0x0101_000e),
    ("exported", 0x0101_0010),
    ("excludeFromRecents", 0x0101_0017),
    ("value", 0x0101_0024),
    ("scheme", 0x0101_0027),
    ("host", 0x0101_0028),
    ("pathPattern", 0x0101_002c),
    ("targetActivity", 0x0101_0202),
    ("minSdkVersion", 0x0101_020c),
    ("drawable", 0x0101_0199),
    ("versionCode", 0x0101_021b),
    ("versionName", 0x0101_021c),
    ("targetSdkVersion", 0x0101_0270),
    ("autoVerify", 0x0101_04ee),
    ("appComponentFactory", 0x0101_057a),
];

#[derive(Clone)]
pub enum Value {
    Text(String),
    Integer(u32),
    Flag(bool),
    Reference(u32),
}

#[derive(Clone)]
pub struct Attribute {
    pub android: bool,
    pub name: String,
    pub value: Value,
}

#[derive(Clone)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<Attribute>,
    pub children: Vec<Element>,
}

pub fn android(name: &str, value: Value) -> Attribute {
    Attribute {
        android: true,
        name: name.to_owned(),
        value,
    }
}

pub fn plain(name: &str, value: Value) -> Attribute {
    Attribute {
        android: false,
        name: name.to_owned(),
        value,
    }
}

pub fn element(name: &str, attributes: Vec<Attribute>, children: Vec<Element>) -> Element {
    Element {
        name: name.to_owned(),
        attributes,
        children,
    }
}

fn resource_id(name: &str) -> Result<u32, String> {
    ANDROID_ATTRIBUTES
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, id)| *id)
        .ok_or_else(|| format!("no resource id for android:{name}"))
}

struct Strings {
    order: Vec<String>,
    index: BTreeMap<String, u32>,
}

impl Strings {
    fn intern(&mut self, text: &str) -> u32 {
        if let Some(index) = self.index.get(text) {
            return *index;
        }

        let index = self.order.len() as u32;
        self.order.push(text.to_owned());
        self.index.insert(text.to_owned(), index);
        index
    }

    fn get(&self, text: &str) -> u32 {
        self.index[text]
    }
}

fn collect_resource_names(node: &Element, names: &mut Vec<String>) {
    for attribute in node.attributes.iter().filter(|attribute| attribute.android) {
        if !names.contains(&attribute.name) {
            names.push(attribute.name.clone());
        }
    }

    for child in &node.children {
        collect_resource_names(child, names);
    }
}

fn collect_strings(node: &Element, strings: &mut Strings) {
    strings.intern(&node.name);

    for attribute in &node.attributes {
        strings.intern(&attribute.name);

        if let Value::Text(text) = &attribute.value {
            strings.intern(text);
        }
    }

    for child in &node.children {
        collect_strings(child, strings);
    }
}

fn put_u16(output: &mut Vec<u8>, value: u16) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn put_u32(output: &mut Vec<u8>, value: u32) {
    output.extend_from_slice(&value.to_le_bytes());
}

fn chunk(kind: u16, header_size: u16, body: &[u8]) -> Vec<u8> {
    let mut output = Vec::new();
    put_u16(&mut output, kind);
    put_u16(&mut output, header_size);
    put_u32(&mut output, (body.len() + 8) as u32);
    output.extend_from_slice(body);
    output
}

pub(crate) fn string_pool(strings: &[String]) -> Vec<u8> {
    let encoded: Vec<Vec<u8>> = strings
        .iter()
        .map(|text| crate::axml::encode_string(text, true))
        .collect();
    let mut data = Vec::new();
    let mut offsets = Vec::new();

    for bytes in &encoded {
        offsets.push(data.len() as u32);
        data.extend_from_slice(bytes);
    }

    while !data.len().is_multiple_of(4) {
        data.push(0);
    }

    let header_size = 28u32;
    let strings_start = header_size + 4 * strings.len() as u32;
    let mut body = Vec::new();
    put_u32(&mut body, strings.len() as u32);
    put_u32(&mut body, 0);
    put_u32(&mut body, UTF8_FLAG);
    put_u32(&mut body, strings_start);
    put_u32(&mut body, 0);

    for offset in offsets {
        put_u32(&mut body, offset);
    }

    body.extend_from_slice(&data);
    chunk(STRING_POOL, header_size as u16, &body)
}

fn node_body(line: u32) -> Vec<u8> {
    let mut body = Vec::new();
    put_u32(&mut body, line);
    put_u32(&mut body, NO_INDEX);
    body
}

fn typed_value(value: &Value, strings: &Strings) -> (u32, u8, u32) {
    match value {
        Value::Text(text) => (strings.get(text), TYPE_STRING, strings.get(text)),
        Value::Integer(number) => (NO_INDEX, TYPE_INT_DEC, *number),
        Value::Flag(flag) => (NO_INDEX, TYPE_BOOLEAN, if *flag { NO_INDEX } else { 0 }),
        Value::Reference(resource) => (NO_INDEX, TYPE_REFERENCE, *resource),
    }
}

fn write_element(node: &Element, strings: &Strings, namespace: u32, output: &mut Vec<u8>) {
    let mut attributes = node.attributes.clone();
    attributes.sort_by_key(|attribute| {
        (
            !attribute.android,
            resource_id(&attribute.name).unwrap_or(u32::MAX),
        )
    });
    let mut body = node_body(1);
    put_u32(&mut body, NO_INDEX);
    put_u32(&mut body, strings.get(&node.name));
    put_u16(&mut body, ATTRIBUTE_SIZE);
    put_u16(&mut body, ATTRIBUTE_SIZE);
    put_u16(&mut body, attributes.len() as u16);
    put_u16(&mut body, 0);
    put_u16(&mut body, 0);
    put_u16(&mut body, 0);

    for attribute in &attributes {
        let (raw, kind, data) = typed_value(&attribute.value, strings);
        put_u32(
            &mut body,
            if attribute.android {
                namespace
            } else {
                NO_INDEX
            },
        );
        put_u32(&mut body, strings.get(&attribute.name));
        put_u32(&mut body, raw);
        put_u16(&mut body, 8);
        body.push(0);
        body.push(kind);
        put_u32(&mut body, data);
    }

    output.extend(chunk(START_ELEMENT, NODE_HEADER, &body));

    for child in &node.children {
        write_element(child, strings, namespace, output);
    }

    let mut end = node_body(1);
    put_u32(&mut end, NO_INDEX);
    put_u32(&mut end, strings.get(&node.name));
    output.extend(chunk(END_ELEMENT, NODE_HEADER, &end));
}

fn namespace_chunk(kind: u16, strings: &Strings) -> Vec<u8> {
    let mut body = node_body(1);
    put_u32(&mut body, strings.get(ANDROID_PREFIX));
    put_u32(&mut body, strings.get(ANDROID_NAMESPACE));
    chunk(kind, NODE_HEADER, &body)
}

pub fn write(root: &Element) -> Result<Vec<u8>, String> {
    let mut resource_names = Vec::new();
    collect_resource_names(root, &mut resource_names);
    let ids = resource_names
        .iter()
        .map(|name| resource_id(name))
        .collect::<Result<Vec<u32>, String>>()?;

    let mut strings = Strings {
        order: Vec::new(),
        index: BTreeMap::new(),
    };

    for name in &resource_names {
        strings.intern(name);
    }

    strings.intern(ANDROID_PREFIX);
    strings.intern(ANDROID_NAMESPACE);
    collect_strings(root, &mut strings);
    let namespace = strings.get(ANDROID_NAMESPACE);
    let mut body = string_pool(&strings.order);
    let mut map = Vec::new();

    for id in ids {
        put_u32(&mut map, id);
    }

    body.extend(chunk(RESOURCE_MAP, 8, &map));
    body.extend(namespace_chunk(START_NAMESPACE, &strings));
    write_element(root, &strings, namespace, &mut body);
    body.extend(namespace_chunk(END_NAMESPACE, &strings));
    Ok(chunk(XML_CHUNK, 8, &body))
}
