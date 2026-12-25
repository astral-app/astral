use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Seek};
use std::path::PathBuf;

use serde::Serialize;

use crate::android;
use astral_tools_build::compat;
use astral_tools_build::controls;
use astral_tools_build::flags::Flags;
use astral_tools_build::phoenix::{ANDROID_LIBRARIES, opens_android_access_gate};
use astral_tools_build::repo;
use astral_tools_build::selector_strings;
use astral_tools_build::used_controls;

const DEX_ENDIAN_CONSTANT: u32 = 0x1234_5678;
const PACKED_SWITCH_PAYLOAD: u16 = 0x0100;
const SPARSE_SWITCH_PAYLOAD: u16 = 0x0200;
const FILL_ARRAY_DATA_PAYLOAD: u16 = 0x0300;
const CONST_WIDE: u16 = 0x18;
const INVOKE_POLYMORPHIC: u16 = 0xfa;
const INVOKE_POLYMORPHIC_RANGE: u16 = 0xfb;
const DEX_HEADER_SIZE: usize = 112;

const MAXIMUM_DEX_SIZE: u64 = 128 << 20;
const TABLE_LIMIT: u32 = 1 << 22;

const GUEST_HOSTS: [&str; 2] = [
    "Lcom/discord/nativeapp/leyline/bridge/GuestHost;",
    "Lcom/discord/nativeapp/bridge/GuestHost;",
];

const MAIN_ACTIVITY: &str = "Lcom/discord/nativeapp/MainActivity;";
const APPLY_OPS: &str = "GuestHost.applyOps([B, int)";
const HOST_INVOKE: &str = "GuestHost.invoke([B)";
const STRINGS: &str = "assets/data/rn-strings.json";
const EVENT_CALLBACK: &str = "GuestHost event callback";
const USAGE: &str = "usage: astral android-compat (--channel <stable|beta|alpha> | --apk <Discord.apk> [--apk <split.apk> ...]) [--results android-compat.toml] [--report android-compat.md] [--baseline android-compat.toml] [--write-kinds]";

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AndroidCompat {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub channel: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub version_code: i64,
    pub apks: Vec<String>,
    pub phoenix: bool,
    pub supported: bool,
    pub dex_files: Vec<String>,
    pub classes: BTreeMap<String, bool>,
    pub methods: BTreeMap<String, bool>,
    pub properties_found: usize,
    pub properties_expected: usize,
    pub missing_properties: Vec<String>,
    pub events: BTreeMap<String, bool>,
    pub optional_network_hooks: BTreeMap<String, bool>,
    pub missing_hook_anchors: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_gate: Option<bool>,
    pub controls: BTreeSet<String>,
    pub used_controls: BTreeSet<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lost_controls: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missing_strings: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changed_property_kinds: Vec<String>,
    #[serde(skip)]
    pub property_kinds: BTreeMap<String, BTreeSet<String>>,
}

fn is_zero(value: &i64) -> bool {
    *value == 0
}

#[derive(Clone)]
pub struct DexMethod {
    pub class: String,
    pub name: String,
    pub signature: String,
}

#[derive(Default)]
pub struct DexIndex {
    pub strings: BTreeSet<String>,
    pub classes: BTreeSet<String>,
    pub methods: Vec<DexMethod>,
    pub registrations: Vec<Registration>,
}

#[derive(Clone)]
pub struct Registration {
    pub class: String,
    pub method: String,
    pub signature: String,
    pub property: String,
}

const REGISTRAR_SIGNATURE: &str = "(Ljava/lang/String;Lkotlin/jvm/functions/Function2;)V";

const KIND_ANCHORS: [(&str, &str); 6] = [
    ("boolean", "accessibilityBusy"),
    ("number", "fontSize"),
    ("string", "accessibilityHint"),
    ("list", "accessibilityActions"),
    ("object", "shadow"),
    ("dynamic", "accessibilityLabel"),
];

const CONST_STRING: u16 = 0x1a;
const CONST_STRING_JUMBO: u16 = 0x1b;
const INVOKE_VIRTUAL: u16 = 0x6e;
const INVOKE_VIRTUAL_RANGE: u16 = 0x74;

struct Dex<'a> {
    data: &'a [u8],
}

impl Dex<'_> {
    fn u32(&self, offset: usize) -> Result<u32, String> {
        self.data
            .get(offset..offset + 4)
            .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
            .ok_or_else(|| "DEX read is out of bounds".into())
    }

    fn u16(&self, offset: usize) -> Result<u16, String> {
        self.data
            .get(offset..offset + 2)
            .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
            .ok_or_else(|| "DEX read is out of bounds".into())
    }

    fn uleb(&self, cursor: &mut usize) -> Result<u32, String> {
        let mut value = 0u32;

        for shift in (0..35).step_by(7) {
            let current = *self
                .data
                .get(*cursor)
                .ok_or("DEX variable-length integer is truncated")?;
            *cursor += 1;
            value |= u32::from(current & 0x7f).wrapping_shl(shift);

            if current & 0x80 == 0 {
                return Ok(value);
            }
        }

        Err("DEX variable-length integer is invalid".into())
    }

    fn range(&self, offset: u32, count: u32, stride: u32) -> Result<usize, String> {
        if u64::from(offset) + u64::from(count) * u64::from(stride) > self.data.len() as u64 {
            return Err("DEX index section is out of bounds".into());
        }

        Ok(offset as usize)
    }

    fn string_at(&self, offset: u32) -> Result<String, String> {
        if offset as usize >= self.data.len() {
            return Err("DEX string offset is out of bounds".into());
        }

        let mut cursor = offset as usize;
        self.uleb(&mut cursor)?;
        let length = self.data[cursor..]
            .iter()
            .position(|byte| *byte == 0)
            .ok_or("DEX string is not terminated")?;
        Ok(String::from_utf8_lossy(&self.data[cursor..cursor + length]).into_owned())
    }
}

struct Header {
    strings: (u32, u32),
    types: (u32, u32),
    protos: (u32, u32),
    fields: (u32, u32),
    methods: (u32, u32),
    classes: (u32, u32),
}

fn header(dex: &Dex) -> Result<Header, String> {
    let data = dex.data;

    if data.len() < DEX_HEADER_SIZE || &data[..4] != b"dex\n" || data[7] != 0 {
        return Err("APK contains an invalid DEX file".into());
    }

    if dex.u32(40)? != DEX_ENDIAN_CONSTANT {
        return Err("APK contains a DEX file with an unsupported byte order".into());
    }

    if dex.u32(32)? as usize != data.len() || dex.u32(36)? != DEX_HEADER_SIZE as u32 {
        return Err("APK contains a DEX file with an invalid header".into());
    }

    let pair =
        |offset| -> Result<(u32, u32), String> { Ok((dex.u32(offset)?, dex.u32(offset + 4)?)) };

    let header = Header {
        strings: pair(56)?,
        types: pair(64)?,
        protos: pair(72)?,
        fields: pair(80)?,
        methods: pair(88)?,
        classes: pair(96)?,
    };

    let counts = [
        header.strings.0,
        header.types.0,
        header.protos.0,
        header.fields.0,
        header.methods.0,
        header.classes.0,
    ];

    if counts.iter().any(|count| *count > TABLE_LIMIT) {
        return Err("DEX index table exceeds the scanner limit".into());
    }

    Ok(header)
}

fn prototypes(dex: &Dex, header: &Header, types: &[String]) -> Result<Vec<String>, String> {
    let base = dex.range(header.protos.1, header.protos.0, 12)?;
    let mut signatures = Vec::with_capacity(header.protos.0 as usize);

    for index in 0..header.protos.0 as usize {
        let entry = base + index * 12;
        let return_type = dex.u32(entry + 4)? as usize;
        let parameters = dex.u32(entry + 8)? as usize;
        let returned = types
            .get(return_type)
            .ok_or("DEX method prototype has an invalid return type")?;
        let mut signature = String::from("(");

        if parameters != 0 {
            let count =
                dex.u32(parameters)
                    .map_err(|_| "DEX parameter list is out of bounds")? as usize;

            if count > 1 << 16 || parameters + 4 + count * 2 > dex.data.len() {
                return Err("DEX parameter list is invalid".into());
            }

            for parameter in 0..count {
                let kind = dex.u16(parameters + 4 + parameter * 2)? as usize;
                signature.push_str(
                    types
                        .get(kind)
                        .ok_or("DEX method parameter has an invalid type")?,
                );
            }
        }

        signature.push(')');
        signature.push_str(returned);
        signatures.push(signature);
    }

    Ok(signatures)
}

fn declared_methods(
    dex: &Dex,
    header: &Header,
    table: &[DexMethod],
    cursor: &mut usize,
) -> Result<Vec<(DexMethod, u32)>, String> {
    let static_fields = dex.uleb(cursor)?;
    let instance_fields = dex.uleb(cursor)?;
    let direct = dex.uleb(cursor)?;
    let virtual_methods = dex.uleb(cursor)?;

    if u64::from(static_fields) + u64::from(instance_fields) > u64::from(header.fields.0)
        || u64::from(direct) + u64::from(virtual_methods) > u64::from(header.methods.0)
    {
        return Err("DEX class data contains an invalid member count".into());
    }

    for _ in 0..static_fields + instance_fields {
        dex.uleb(cursor)?;
        dex.uleb(cursor)?;
    }

    let mut methods = Vec::new();

    for count in [direct, virtual_methods] {
        let mut index = 0u32;

        for _ in 0..count {
            index = index.wrapping_add(dex.uleb(cursor)?);
            dex.uleb(cursor)?;
            let code = dex.uleb(cursor)?;
            let method = table
                .get(index as usize)
                .cloned()
                .ok_or("DEX class method has an invalid index")?;
            methods.push((method, code));
        }
    }

    Ok(methods)
}

fn instruction_width(dex: &Dex, at: usize) -> Result<usize, String> {
    let unit = dex.u16(at)?;

    let width = match unit {
        PACKED_SWITCH_PAYLOAD => usize::from(dex.u16(at + 2)?) * 2 + 4,
        SPARSE_SWITCH_PAYLOAD => usize::from(dex.u16(at + 2)?) * 4 + 2,
        FILL_ARRAY_DATA_PAYLOAD => {
            let element = dex.u16(at + 2)? as usize;
            let count = dex.u32(at + 4)? as usize;
            (element * count).div_ceil(2) + 4
        }
        _ => opcode_width(unit & 0xff),
    };

    Ok(width)
}

fn opcode_width(opcode: u16) -> usize {
    match opcode {
        0x02
        | 0x05
        | 0x08
        | 0x13
        | 0x15
        | 0x16
        | 0x19
        | 0x1a
        | 0x1c
        | 0x1f
        | 0x20
        | 0x22
        | 0x23
        | 0x29
        | 0x2d..=0x3d
        | 0x44..=0x6d
        | 0x90..=0xaf
        | 0xd0..=0xe2
        | 0xfe
        | 0xff => 2,
        0x03
        | 0x06
        | 0x09
        | 0x14
        | 0x17
        | 0x1b
        | 0x24..=0x26
        | 0x2a..=0x2c
        | 0x6e..=0x72
        | 0x74..=0x78
        | 0xfc
        | 0xfd => 3,
        CONST_WIDE => 5,
        INVOKE_POLYMORPHIC | INVOKE_POLYMORPHIC_RANGE => 4,
        _ => 1,
    }
}

fn parameter_slots(signature: &str) -> Vec<(usize, bool)> {
    let inner = signature
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(')'))
        .map_or("", |(parameters, _)| parameters);
    let mut slots = Vec::new();
    let (mut slot, mut rest) = (1usize, inner);

    while let Some(first) = rest.chars().next() {
        let array = rest.len() - rest.trim_start_matches('[').len();
        let element = &rest[array..];

        let length = match element.chars().next() {
            Some('L') => element.find(';').map_or(element.len(), |end| end + 1),
            _ => 1,
        };

        let descriptor = &rest[..array + length];
        slots.push((slot, descriptor == "Ljava/lang/String;"));
        slot += if array == 0 && (first == 'J' || first == 'D') {
            2
        } else {
            1
        };
        rest = &rest[array + length..];
    }

    slots
}

fn invoke_registers(dex: &Dex, at: usize, unit: u16) -> Result<Vec<u16>, String> {
    if unit & 0xff == INVOKE_VIRTUAL_RANGE {
        let first = dex.u16(at + 4)?;
        return Ok((0..unit >> 8)
            .map(|offset| first.wrapping_add(offset))
            .collect());
    }

    let packed = dex.u16(at + 4)?;
    let all = [
        packed & 0xf,
        (packed >> 4) & 0xf,
        (packed >> 8) & 0xf,
        packed >> 12,
        (unit >> 8) & 0xf,
    ];
    Ok(all[..usize::from(unit >> 12).min(5)].to_vec())
}

struct Code<'a> {
    strings: &'a [String],
    wanted: &'a [bool],
    table: &'a [DexMethod],
}

fn code_registrations(
    dex: &Dex,
    offset: usize,
    code: &Code,
    found: &mut Vec<Registration>,
) -> Result<(), String> {
    let units = dex.u32(offset + 12)? as usize;
    let start = offset + 16;
    let end = start + units * 2;
    let mut loaded: BTreeMap<u16, usize> = BTreeMap::new();
    let mut at = start;

    while at < end {
        let unit = dex.u16(at)?;

        match unit & 0xff {
            CONST_STRING => {
                loaded.insert(unit >> 8, usize::from(dex.u16(at + 2)?));
            }
            CONST_STRING_JUMBO => {
                loaded.insert(unit >> 8, dex.u32(at + 2)? as usize);
            }
            INVOKE_VIRTUAL | INVOKE_VIRTUAL_RANGE if !loaded.is_empty() => {
                record_invoke(dex, at, unit, &loaded, code, found)?;
            }
            _ => {}
        }

        at += instruction_width(dex, at)? * 2;
    }

    Ok(())
}

fn record_invoke(
    dex: &Dex,
    at: usize,
    unit: u16,
    loaded: &BTreeMap<u16, usize>,
    code: &Code,
    found: &mut Vec<Registration>,
) -> Result<(), String> {
    let Some(method) = code.table.get(usize::from(dex.u16(at + 2)?)) else {
        return Ok(());
    };

    let registers = invoke_registers(dex, at, unit)?;

    for (slot, is_string) in parameter_slots(&method.signature) {
        let Some(index) = registers
            .get(slot)
            .and_then(|register| loaded.get(register))
        else {
            continue;
        };

        if is_string && code.wanted.get(*index).copied().unwrap_or(false) {
            found.push(Registration {
                class: method.class.clone(),
                method: method.name.clone(),
                signature: method.signature.clone(),
                property: code.strings[*index].clone(),
            });
        }
    }

    Ok(())
}

pub fn parse_dex(data: &[u8], wanted: &BTreeSet<&str>) -> Result<DexIndex, String> {
    let dex = Dex { data };
    let header = header(&dex)?;
    let string_base = dex.range(header.strings.1, header.strings.0, 4)?;
    let type_base = dex.range(header.types.1, header.types.0, 4)?;
    dex.range(header.fields.1, header.fields.0, 8)?;
    let method_base = dex.range(header.methods.1, header.methods.0, 8)?;
    let class_base = dex.range(header.classes.1, header.classes.0, 32)?;
    let mut result = DexIndex::default();
    let mut strings = Vec::with_capacity(header.strings.0 as usize);

    for index in 0..header.strings.0 as usize {
        let value = dex.string_at(dex.u32(string_base + index * 4)?)?;
        result.strings.insert(value.clone());
        strings.push(value);
    }

    let types = (0..header.types.0 as usize)
        .map(|index| {
            let string = dex.u32(type_base + index * 4)? as usize;
            strings
                .get(string)
                .cloned()
                .ok_or_else(|| "DEX type has an invalid descriptor index".to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let signatures = prototypes(&dex, &header, &types)?;
    let wanted: Vec<bool> = strings
        .iter()
        .map(|value| wanted.contains(value.as_str()))
        .collect();
    let table = (0..header.methods.0 as usize)
        .map(|index| {
            let entry = method_base + index * 8;
            let (class, proto, name) = (
                dex.u16(entry)? as usize,
                dex.u16(entry + 2)? as usize,
                dex.u32(entry + 4)? as usize,
            );

            match (types.get(class), signatures.get(proto), strings.get(name)) {
                (Some(class), Some(signature), Some(name)) => Ok(DexMethod {
                    class: class.clone(),
                    name: name.clone(),
                    signature: signature.clone(),
                }),
                _ => Err("DEX method has an invalid index".to_owned()),
            }
        })
        .collect::<Result<Vec<_>, _>>()?;

    for index in 0..header.classes.0 as usize {
        let entry = class_base + index * 32;
        let class = types
            .get(dex.u32(entry)? as usize)
            .ok_or("DEX class has an invalid type index")?;
        result.classes.insert(class.clone());
        let data_offset = dex.u32(entry + 24)? as usize;

        if data_offset != 0 {
            let mut cursor = data_offset;

            for (method, code) in declared_methods(&dex, &header, &table, &mut cursor)? {
                if code != 0 {
                    let context = Code {
                        strings: &strings,
                        wanted: &wanted,
                        table: &table,
                    };

                    code_registrations(&dex, code as usize, &context, &mut result.registrations)?;
                }

                result.methods.push(method);
            }
        }
    }

    Ok(result)
}

fn base_name(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

fn is_dex_name(name: &str) -> bool {
    name == "classes.dex"
        || name
            .strip_prefix("classes")
            .and_then(|rest| rest.strip_suffix(".dex"))
            .and_then(|middle| middle.parse::<i64>().ok())
            .is_some_and(|number| number >= 2)
}

fn dex_entries(archive: &zip::ZipArchive<Box<dyn ReadSeek>>) -> Vec<String> {
    let mut names: Vec<String> = archive
        .file_names()
        .filter_map(Result::ok)
        .filter(|name| is_dex_name(base_name(name)))
        .map(std::borrow::Cow::into_owned)
        .collect();

    names.sort();
    names
}

fn phoenix_anchors() -> Result<Vec<String>, String> {
    let source = repo::read(&repo::path(&[
        "apps",
        "android",
        "native",
        "src",
        "phoenix",
        "classes.rs",
    ]))?;
    let pattern = regex::Regex::new(r#"const [A-Z_]+_ANCHOR: &str = "([^"]+)";"#)
        .map_err(|error| error.to_string())?;
    let anchors: Vec<String> = pattern
        .captures_iter(&source)
        .map(|found| found[1].to_owned())
        .collect();

    if anchors.is_empty() {
        return Err("could not read apps/android/native/src/phoenix/classes.rs".into());
    }

    Ok(anchors)
}

pub fn property_kinds(
    registrations: &[Registration],
    properties: &[String],
) -> BTreeMap<String, BTreeSet<String>> {
    let wanted: BTreeSet<&str> = properties.iter().map(String::as_str).collect();
    let relevant: Vec<&Registration> = registrations.iter().collect();
    let mut kinds: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    let mut add = |property: &str, kind: &str| {
        if !wanted.contains(property) {
            return;
        }

        kinds
            .entry(property.to_owned())
            .or_default()
            .insert(kind.to_owned());
    };

    for (kind, properties) in registrar_kinds(&relevant) {
        for property in properties {
            add(property, kind);
        }
    }

    let readers = reader_classes(&relevant);

    for registration in relevant
        .iter()
        .filter(|registration| readers.contains(&registration.class))
    {
        if let Some(kind) = return_kind(&registration.signature, &readers) {
            add(&registration.property, kind);
        }
    }

    kinds
}

fn registrar_kinds<'a>(relevant: &[&'a Registration]) -> Vec<(&'static str, BTreeSet<&'a str>)> {
    let mut by_registrar: BTreeMap<(&str, &str), BTreeSet<&str>> = BTreeMap::new();

    for registration in relevant
        .iter()
        .filter(|registration| registration.signature == REGISTRAR_SIGNATURE)
    {
        by_registrar
            .entry((&registration.class, &registration.method))
            .or_default()
            .insert(&registration.property);
    }

    by_registrar
        .into_values()
        .filter_map(|properties| {
            let (kind, _) = KIND_ANCHORS
                .iter()
                .find(|(_, anchor)| properties.contains(anchor))?;
            Some((*kind, properties))
        })
        .collect()
}

const FRAMEWORK_PREFIXES: [&str; 5] = [
    "Lkotlin/",
    "Ljava/",
    "Landroid/",
    "Landroidx/",
    "Lcom/facebook/",
];

const READER_MINIMUM: usize = 5;

fn reader_classes(relevant: &[&Registration]) -> BTreeSet<String> {
    let mut names: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();

    for registration in relevant.iter().filter(|registration| {
        registration.signature != REGISTRAR_SIGNATURE
            && !registration.signature.ends_with(")V")
            && !FRAMEWORK_PREFIXES
                .iter()
                .any(|prefix| registration.class.starts_with(prefix))
    }) {
        names
            .entry(&registration.class)
            .or_default()
            .insert(&registration.property);
    }

    names
        .into_iter()
        .filter(|(_, properties)| properties.len() >= READER_MINIMUM)
        .map(|(class, _)| class.to_owned())
        .collect()
}

pub fn return_kind(signature: &str, readers: &BTreeSet<String>) -> Option<&'static str> {
    let (_, returned) = signature.split_once(')')?;

    if readers.contains(returned) {
        return Some("object");
    }

    Some(match returned {
        "Z" => "boolean",
        "I"
        | "J"
        | "F"
        | "D"
        | "Ljava/lang/Integer;"
        | "Ljava/lang/Float;"
        | "Ljava/lang/Double;"
        | "Ljava/lang/Number;" => "number",
        "Ljava/lang/String;" | "Ljava/lang/CharSequence;" => "string",
        "Ljava/util/List;" | "Lcom/facebook/react/bridge/ReadableArray;" => "list",
        "Ljava/util/Map;" | "Lcom/facebook/react/bridge/ReadableMap;" => "object",
        "Ljava/lang/Object;" => "dynamic",
        _ => return None,
    })
}

fn kinds_path() -> PathBuf {
    repo::path(&["crates", "wire", "src", "property-kinds.toml"])
}

pub fn parse_recorded_kinds(source: &str) -> Result<BTreeMap<String, BTreeSet<String>>, String> {
    toml::from_str(source).map_err(|error| format!("Failed to parse property-kinds.toml: {error}"))
}

pub fn render_recorded_kinds(
    properties: &[String],
    kinds: &BTreeMap<String, BTreeSet<String>>,
) -> String {
    let mut names: Vec<&String> = properties.iter().collect();
    names.sort();
    names
        .into_iter()
        .filter_map(|name| {
            let found: Vec<String> = kinds
                .get(name)?
                .iter()
                .map(|kind| format!("\"{kind}\""))
                .collect();
            Some(format!("{name} = [{}]\n", found.join(", ")))
        })
        .collect()
}

const ANY_KIND: &str = "dynamic";

pub fn kinds_conflict(recorded: &BTreeSet<String>, found: &BTreeSet<String>) -> bool {
    !recorded.contains(ANY_KIND) && !found.contains(ANY_KIND) && recorded.is_disjoint(found)
}

pub fn compare_kinds(result: &mut AndroidCompat, recorded: &BTreeMap<String, BTreeSet<String>>) {
    result.changed_property_kinds = recorded
        .iter()
        .filter_map(|(name, kinds)| {
            let found = result.property_kinds.get(name)?;
            kinds_conflict(kinds, found).then(|| {
                let before: Vec<&str> = kinds.iter().map(String::as_str).collect();
                let now: Vec<&str> = found.iter().map(String::as_str).collect();
                format!("{name}: {} -> {}", before.join("|"), now.join("|"))
            })
        })
        .collect();

    if !result.changed_property_kinds.is_empty() {
        result.supported = false;
    }
}

pub fn dex_descriptor(class: &str) -> String {
    format!("L{};", class.replace('.', "/"))
}

pub fn properties() -> Result<Vec<String>, String> {
    let source = repo::read(&repo::path(&["crates", "wire", "properties.toml"]))?;
    let properties: Vec<String> = source
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, _)| name.trim().to_owned())
        .collect();

    if properties.is_empty() {
        return Err("could not read astral's Phoenix property list".into());
    }

    Ok(properties)
}

fn read_dex(
    archive: &mut zip::ZipArchive<Box<dyn ReadSeek>>,
    name: &str,
) -> Result<Vec<u8>, String> {
    let entry = archive
        .by_name(name)
        .map_err(|_| "DEX entry disappeared while scanning the APK".to_owned())?;
    let mut data = Vec::new();
    entry
        .take(MAXIMUM_DEX_SIZE + 1)
        .read_to_end(&mut data)
        .map_err(|error| error.to_string())?;

    if data.len() as u64 > MAXIMUM_DEX_SIZE {
        return Err(format!(
            "{} exceeds the DEX scanner size limit",
            base_name(name)
        ));
    }

    Ok(data)
}

pub trait ReadSeek: Read + Seek {}

impl<T: Read + Seek> ReadSeek for T {}

pub type Source = (String, Box<dyn ReadSeek>);

#[derive(Default)]
pub struct Used {
    pub strings: BTreeSet<String>,
    pub controls: BTreeSet<String>,
}

fn scan_libraries(
    archive: &mut zip::ZipArchive<Box<dyn ReadSeek>>,
    used: &BTreeSet<String>,
    result: &mut AndroidCompat,
) -> Result<(), String> {
    for library in ANDROID_LIBRARIES {
        let Some(index) = archive.index_for_name(&format!("lib/arm64-v8a/{library}")) else {
            continue;
        };

        let mut data = Vec::new();
        archive
            .by_index(index)
            .map_err(|error| error.to_string())?
            .read_to_end(&mut data)
            .map_err(|error| format!("Failed to read {library}: {error}"))?;

        let opens = result.access_gate.unwrap_or(false) || opens_android_access_gate(&data);
        result.access_gate = Some(opens);
        result.controls.extend(controls::named_controls(&data));
        result
            .used_controls
            .extend(used_controls::held(&data, used));
    }

    Ok(())
}

fn missing_strings(
    archive: &mut zip::ZipArchive<Box<dyn ReadSeek>>,
    wanted: &BTreeSet<String>,
) -> Result<Vec<String>, String> {
    if wanted.is_empty() || archive.index_for_name(STRINGS).is_none() {
        return Ok(Vec::new());
    }

    astral_core::discord::strings::missing_from_archive(archive, wanted)
        .map_err(|error| format!("Failed to read Discord's strings: {error}"))
}

fn combine(
    sources: Vec<Source>,
    properties: &[String],
    used: &Used,
    result: &mut AndroidCompat,
) -> Result<DexIndex, String> {
    let wanted: BTreeSet<&str> = properties
        .iter()
        .map(String::as_str)
        .chain(KIND_ANCHORS.iter().map(|(_, anchor)| *anchor))
        .collect();
    let mut combined = DexIndex::default();

    for (apk_name, reader) in sources {
        let mut archive = zip::ZipArchive::new(reader)
            .map_err(|error| format!("Failed to read {apk_name}: {error}"))?;
        scan_libraries(&mut archive, &used.controls, result)?;
        result
            .missing_strings
            .extend(missing_strings(&mut archive, &used.strings)?);
        let names = dex_entries(&archive);

        if names.is_empty() {
            continue;
        }

        result.apks.push(apk_name.clone());

        for name in names {
            let parsed = parse_dex(&read_dex(&mut archive, &name)?, &wanted)
                .map_err(|error| format!("{}: {error}", base_name(&name)))?;
            result
                .dex_files
                .push(format!("{apk_name}:{}", base_name(&name)));
            combined.strings.extend(parsed.strings);
            combined.classes.extend(parsed.classes);
            combined.methods.extend(parsed.methods);
            combined.registrations.extend(parsed.registrations);
        }
    }

    if result.dex_files.is_empty() {
        return Err("the supplied APKs contain no DEX files".into());
    }

    Ok(combined)
}

fn static_event_dispatch(signature: &str) -> bool {
    GUEST_HOSTS.iter().any(|host| {
        signature
            .strip_prefix(&format!("({host}[BLkotlin/jvm/functions/Function0;L"))
            .and_then(|rest| rest.split_once(';'))
            .is_some_and(|(_, tail)| tail == "I)V")
    })
}

fn record_methods(combined: &DexIndex, result: &mut AndroidCompat) {
    for method in &combined.methods {
        if GUEST_HOSTS.contains(&method.class.as_str()) {
            if method.name == "applyOps" && method.signature.starts_with("([BI)") {
                result.methods.insert(APPLY_OPS.into(), true);
            }

            if method.name == "invoke" && method.signature.starts_with("([B)") {
                result.methods.insert(HOST_INVOKE.into(), true);
            }

            if method.signature == "([BLkotlin/jvm/functions/Function0;)V"
                || static_event_dispatch(&method.signature)
            {
                result.methods.insert(EVENT_CALLBACK.into(), true);
            }
        }

        if method.class != MAIN_ACTIVITY {
            continue;
        }

        let expected = match method.name.as_str() {
            "onResume" | "onPause" => "()V",
            "onActivityResult" => "(IILandroid/content/Intent;)V",
            _ => continue,
        };

        if method.signature == expected {
            result
                .methods
                .insert(format!("MainActivity.{}", method.name), true);
        }
    }
}

fn local_sources(apks: &[PathBuf]) -> Result<Vec<Source>, String> {
    apks.iter()
        .map(|apk| {
            let file = File::open(apk)
                .map_err(|error| format!("Failed to open {}: {error}", apk.display()))?;
            let name = apk
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            Ok::<Source, String>((name, Box::new(file)))
        })
        .collect()
}

fn remote_sources(code: i64, splits: &[&str]) -> Result<Vec<Source>, String> {
    splits
        .iter()
        .map(|split| {
            let file = crate::ranged::RangedFile::open(&android::split_url(code, split))
                .map_err(|error| format!("Failed to open Discord {code} {split}: {error}"))?;
            Ok::<Source, String>((format!("{split}.apk"), Box::new(file)))
        })
        .collect()
}

pub fn scan(apks: &[PathBuf], properties: &[String]) -> Result<AndroidCompat, String> {
    scan_sources(local_sources(apks)?, properties, &Used::default())
}

pub fn scan_sources(
    sources: Vec<Source>,
    properties: &[String],
    used: &Used,
) -> Result<AndroidCompat, String> {
    let mut result = AndroidCompat::default();
    let combined = combine(sources, properties, used, &mut result)?;
    let has_class = |class: &str| combined.classes.contains(class);
    let has_string = |value: &str| combined.strings.contains(value);
    let guest_host = GUEST_HOSTS.iter().any(|class| has_class(class));
    result.phoenix = guest_host && has_class(MAIN_ACTIVITY);
    result.classes.insert("GuestHost".into(), guest_host);
    result
        .classes
        .insert("MainActivity".into(), has_class(MAIN_ACTIVITY));
    record_methods(&combined, &mut result);

    for property in properties {
        if has_string(property) {
            result.properties_found += 1;
        } else {
            result.missing_properties.push(property.clone());
        }
    }

    result.missing_properties.sort();
    result.properties_expected = properties.len();
    result.events.insert("press".into(), has_string("press"));
    result.events.insert("change".into(), has_string("change"));
    result.optional_network_hooks.insert(
        "Cronet".into(),
        has_class("Lorg/chromium/net/CronetEngine$Builder;"),
    );
    result.missing_hook_anchors = phoenix_anchors()?
        .into_iter()
        .filter(|anchor| !has_string(anchor))
        .collect();
    result.optional_network_hooks.insert(
        "Phoenix shaded OkHttp".into(),
        result.missing_hook_anchors.is_empty(),
    );
    result.property_kinds = property_kinds(&combined.registrations, properties);
    let method = |name: &str| result.methods.get(name).copied().unwrap_or(false);
    result.supported = result.phoenix
        && result.access_gate != Some(false)
        && method(APPLY_OPS)
        && method(HOST_INVOKE)
        && method(EVENT_CALLBACK)
        && result.properties_expected == result.properties_found
        && has_string("press")
        && has_string("change");
    Ok(result)
}

fn lookup(map: &BTreeMap<String, bool>, key: &str) -> bool {
    map.get(key).copied().unwrap_or(false)
}

pub fn report(result: &AndroidCompat) -> String {
    let status = if result.supported {
        "supported"
    } else {
        "**not supported**"
    };

    let mut report = format!("## astral on Android Phoenix\n\nThis APK is {status}.\n\n");

    if !result.channel.is_empty() {
        report.push_str(&format!(
            "Discord {}, version code {}, read from Google Play.\n\n",
            result.channel, result.version_code
        ));
    }

    report.push_str(&format!(
        "Scanned APKs: `{}`.\n\n",
        result.apks.join("`, `")
    ));
    report.push_str(&format!(
        "Scanned DEX files: `{}`.\n\n",
        result.dex_files.join("`, `")
    ));
    report.push_str("| Check | Result |\n| --- | --- |\n");
    report.push_str(&format!(
        "| Phoenix host classes | GuestHost {}, MainActivity {} |\n",
        lookup(&result.classes, "GuestHost"),
        lookup(&result.classes, "MainActivity")
    ));
    report.push_str(&format!(
        "| `GuestHost.applyOps(byte[], int)` | {} |\n",
        lookup(&result.methods, APPLY_OPS)
    ));
    report.push_str(&format!(
        "| `GuestHost.invoke(byte[])` host calls | {} |\n",
        lookup(&result.methods, HOST_INVOKE)
    ));
    report.push_str(&format!(
        "| GuestHost event callback | {} |\n",
        lookup(&result.methods, EVENT_CALLBACK)
    ));
    report.push_str(&format!(
        "| MainActivity lifecycle/document hooks | resume {}, pause {}, activity result {} |\n",
        lookup(&result.methods, "MainActivity.onResume"),
        lookup(&result.methods, "MainActivity.onPause"),
        lookup(&result.methods, "MainActivity.onActivityResult")
    ));
    report.push_str(&format!(
        "| Phoenix property names | {} / {} |\n",
        result.properties_found, result.properties_expected
    ));
    report.push_str(&format!(
        "| Event identifiers | press {}, change {} |\n",
        lookup(&result.events, "press"),
        lookup(&result.events, "change")
    ));
    report.push_str(&format!(
        "| Optional network hooks | Cronet {}, Phoenix shaded OkHttp {} |\n",
        lookup(&result.optional_network_hooks, "Cronet"),
        lookup(&result.optional_network_hooks, "Phoenix shaded OkHttp")
    ));

    if let Some(opens) = result.access_gate {
        let gate = if opens {
            "opens for non-testers"
        } else {
            "**not found**: the non-tester unlock would not apply"
        };

        report.push_str(&format!("| Access gate | {gate} |\n"));
    }

    if !result.missing_hook_anchors.is_empty() {
        report.push_str(&format!(
            "\nMissing strings that apps/android/native/src/phoenix/classes.rs finds Phoenix's OkHttp classes by: `{}`.\n",
            result.missing_hook_anchors.join("`, `")
        ));
    }

    if !result.missing_strings.is_empty() {
        report.push_str(&format!(
            "\nDiscord no longer has these strings, which addon selectors name: `{}`.\n",
            result.missing_strings.join("`, `")
        ));
    }

    report.push_str(&used_controls::report(&result.lost_controls));

    if !result.missing_properties.is_empty() {
        report.push_str(&format!(
            "\nMissing Phoenix properties: `{}`.\n",
            result.missing_properties.join("`, `")
        ));
    }

    if !result.changed_property_kinds.is_empty() {
        report.push_str(&format!(
            "\nPhoenix properties whose value kind changed from packages/core/wire/property-kinds.toml: `{}`.\n",
            result.changed_property_kinds.join("`, `")
        ));
    }

    report
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("android-compat")
        .list("apk")
        .string("channel", "")
        .string("results", "android-compat.toml")
        .string("report", "android-compat.md")
        .string("baseline", "")
        .boolean("write-kinds")
        .parse(arguments)?;
    let channel = flags.get("channel");
    let listed = flags.all("apk");

    if listed.iter().any(|apk| apk.trim().is_empty()) {
        return Err("APK path cannot be empty".into());
    }

    if listed.is_empty() == channel.is_empty() {
        return Err(USAGE.into());
    }

    let (version_code, sources) = if channel.is_empty() {
        let apks: Vec<PathBuf> = listed.iter().map(PathBuf::from).collect();
        (0, local_sources(&apks)?)
    } else {
        let code = android::version_code(&channel)?;
        (code, remote_sources(code, &android::SCAN_SPLITS)?)
    };

    let properties = properties()?;

    let used = Used {
        strings: selector_strings::used_by_addons()?,
        controls: used_controls::used()?,
    };

    let mut result = scan_sources(sources, &properties, &used)?;
    let held: Vec<String> = result.used_controls.iter().cloned().collect();
    result.lost_controls = used_controls::lost(
        &used_controls::baseline(&flags.get("baseline")),
        &used.controls,
        &held,
    );
    result.supported &= result.lost_controls.is_empty();

    if flags.flag("write-kinds") {
        std::fs::write(
            kinds_path(),
            render_recorded_kinds(&properties, &result.property_kinds),
        )
        .map_err(|error| format!("Failed to write {}: {error}", kinds_path().display()))?;
    }

    compare_kinds(
        &mut result,
        &parse_recorded_kinds(&repo::read(&kinds_path())?)?,
    );
    result.channel = channel;
    result.version_code = version_code;
    let report = report(&result);
    compat::write_results(
        &result,
        &flags.get("results"),
        &flags.get("report"),
        &report,
    )?;

    if !result.supported {
        return Err("this Android Discord build is not supported".into());
    }

    Ok(())
}
