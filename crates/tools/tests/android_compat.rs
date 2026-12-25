use crate::support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use astral_tools::{android_compat, selector_strings};
use support::{temporary, write_zip};

const GUEST_HOST: &str = "Lcom/discord/nativeapp/bridge/GuestHost;";
const LEYLINE_GUEST_HOST: &str = "Lcom/discord/nativeapp/leyline/bridge/GuestHost;";
const LAMBDA: &str = "Lcom/discord/nativeapp/modules/l;";
const MAIN_ACTIVITY: &str = "Lcom/discord/nativeapp/MainActivity;";
const FUNCTION0: &str = "Lkotlin/jvm/functions/Function0;";
const INTENT: &str = "Landroid/content/Intent;";
const STRING: &str = "Ljava/lang/String;";
const FLAG_READER: &str = "flag";
const READING_FLAGS: &str = "readFlags";

fn uleb(data: &mut Vec<u8>, mut value: u32) {
    while value >= 0x80 {
        data.push((value as u8) | 0x80);
        value >>= 7;
    }

    data.push(value as u8);
}

fn put32(data: &mut [u8], offset: usize, value: u32) {
    data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn put16(data: &mut [u8], offset: usize, value: u16) {
    data[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn index_of<T: PartialEq>(items: &[T], item: &T) -> usize {
    items
        .iter()
        .position(|candidate| candidate == item)
        .expect("indexed")
}

fn code_reading(reader: usize, names: &[usize]) -> Vec<u8> {
    let mut units: Vec<u16> = Vec::new();

    for name in names {
        units.extend([0x001a, *name as u16, 0x206e, reader as u16, 0x0001]);
    }

    units.push(0x000e);
    let mut code = vec![0; 12];
    code.extend((units.len() as u32).to_le_bytes());
    code.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
    code
}

fn test_dex() -> Vec<u8> {
    dex_with(GUEST_HOST, false)
}

fn dex_with(guest_host: &str, static_dispatch: bool) -> Vec<u8> {
    let event = if static_dispatch {
        vec![guest_host, "[B", FUNCTION0, LAMBDA, "I"]
    } else {
        vec!["[B", FUNCTION0]
    };

    let prototypes: Vec<(Vec<&str>, &str)> = vec![
        (vec!["[B", "I"], "V"),
        (event, "V"),
        (vec!["I", "I", INTENT], "V"),
        (vec![], "V"),
        (vec!["[B"], "[B"),
        (vec![STRING], "Z"),
    ];
    let declared = [
        (guest_host, "applyOps", 0usize),
        (guest_host, "a", 1),
        (guest_host, "invoke", 4),
        (MAIN_ACTIVITY, "onActivityResult", 2),
        (MAIN_ACTIVITY, "onPause", 3),
        (MAIN_ACTIVITY, "onResume", 3),
        (MAIN_ACTIVITY, FLAG_READER, 5),
        (MAIN_ACTIVITY, READING_FLAGS, 3),
    ];
    let mut strings: Vec<&str> = vec![
        guest_host,
        LAMBDA,
        MAIN_ACTIVITY,
        FUNCTION0,
        INTENT,
        STRING,
        "[B",
        "I",
        "V",
        "Z",
        FLAG_READER,
        READING_FLAGS,
        "applyOps",
        "a",
        "invoke",
        "onActivityResult",
        "onPause",
        "onResume",
        "accessibilityActions",
        "text",
        "uri",
        "press",
        "change",
    ];
    strings.sort_unstable();
    let mut types = vec![
        guest_host,
        LAMBDA,
        MAIN_ACTIVITY,
        FUNCTION0,
        INTENT,
        STRING,
        "[B",
        "I",
        "V",
        "Z",
    ];
    types.sort_unstable();
    let mut methods: Vec<(usize, usize, usize)> = declared
        .iter()
        .map(|(class, name, proto)| (index_of(&types, class), index_of(&strings, name), *proto))
        .collect();
    methods.sort_unstable();
    let mut classes = vec![guest_host, MAIN_ACTIVITY];
    classes.sort_by_key(|class| index_of(&types, class));
    let string_offset = 112;
    let type_offset = string_offset + strings.len() * 4;
    let proto_offset = type_offset + types.len() * 4;
    let method_offset = proto_offset + prototypes.len() * 12;
    let class_offset = method_offset + methods.len() * 8;
    let data_offset = class_offset + classes.len() * 32;
    let mut data = Vec::new();
    let mut string_data = Vec::new();

    for value in &strings {
        string_data.push(data_offset + data.len());
        uleb(&mut data, value.len() as u32);
        data.extend_from_slice(value.as_bytes());
        data.push(0);
    }

    let mut parameter_offsets = vec![0usize; prototypes.len()];

    for (index, (parameters, _)) in prototypes.iter().enumerate() {
        data.resize(data.len().div_ceil(4) * 4, 0);

        if parameters.is_empty() {
            continue;
        }

        parameter_offsets[index] = data_offset + data.len();
        data.extend_from_slice(&(parameters.len() as u32).to_le_bytes());

        for parameter in parameters {
            data.extend_from_slice(&(index_of(&types, parameter) as u16).to_le_bytes());
        }
    }

    let method_named = |name: &str| {
        methods
            .iter()
            .position(|method| method.1 == index_of(&strings, &name))
            .expect("a method")
    };

    data.resize(data.len().div_ceil(4) * 4, 0);
    let code_offset = data_offset + data.len();
    data.extend(code_reading(
        method_named(FLAG_READER),
        &[index_of(&strings, &"text"), index_of(&strings, &"uri")],
    ));
    let reading = method_named(READING_FLAGS);
    let mut class_data = BTreeMap::new();

    for class in &classes {
        class_data.insert(*class, data_offset + data.len());
        let class_index = index_of(&types, class);
        let owned: Vec<usize> = (0..methods.len())
            .filter(|index| methods[*index].0 == class_index)
            .collect();
        uleb(&mut data, 0);
        uleb(&mut data, 0);
        uleb(&mut data, owned.len() as u32);
        uleb(&mut data, 0);
        let mut previous = 0;

        for (position, method) in owned.iter().enumerate() {
            uleb(
                &mut data,
                if position == 0 {
                    *method
                } else {
                    method - previous
                } as u32,
            );
            uleb(&mut data, 1);
            uleb(
                &mut data,
                if *method == reading {
                    code_offset as u32
                } else {
                    0
                },
            );
            previous = *method;
        }
    }

    let mut result = vec![0u8; data_offset + data.len()];
    result[..8].copy_from_slice(b"dex\n039\0");
    let length = result.len() as u32;

    for (offset, value) in [
        (32, length),
        (36, 112),
        (40, 0x1234_5678),
        (56, strings.len() as u32),
        (60, string_offset as u32),
        (64, types.len() as u32),
        (68, type_offset as u32),
        (72, prototypes.len() as u32),
        (76, proto_offset as u32),
        (88, methods.len() as u32),
        (92, method_offset as u32),
        (96, classes.len() as u32),
        (100, class_offset as u32),
    ] {
        put32(&mut result, offset, value);
    }

    for (index, offset) in string_data.iter().enumerate() {
        put32(&mut result, string_offset + index * 4, *offset as u32);
    }

    for (index, descriptor) in types.iter().enumerate() {
        put32(
            &mut result,
            type_offset + index * 4,
            index_of(&strings, descriptor) as u32,
        );
    }

    for (index, (_, returned)) in prototypes.iter().enumerate() {
        put32(
            &mut result,
            proto_offset + index * 12 + 4,
            index_of(&types, returned) as u32,
        );
        put32(
            &mut result,
            proto_offset + index * 12 + 8,
            parameter_offsets[index] as u32,
        );
    }

    for (index, (class, name, proto)) in methods.iter().enumerate() {
        put16(&mut result, method_offset + index * 8, *class as u16);
        put16(&mut result, method_offset + index * 8 + 2, *proto as u16);
        put32(&mut result, method_offset + index * 8 + 4, *name as u32);
    }

    for (index, class) in classes.iter().enumerate() {
        put32(
            &mut result,
            class_offset + index * 32,
            index_of(&types, class) as u32,
        );
        put32(
            &mut result,
            class_offset + index * 32 + 24,
            class_data[class] as u32,
        );
    }

    result[data_offset..].copy_from_slice(&data);

    result
}

fn apk(directory: &std::path::Path, file: &str, dex_name: &str, dex: Vec<u8>) -> PathBuf {
    let path = directory.join(file);
    write_zip(&path, &[(dex_name, dex)]);

    path
}

fn properties(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn scans_phoenix_classes_methods_properties_and_events() {
    let directory = temporary("dex");
    let path = apk(&directory.0, "Discord.apk", "classes.dex", test_dex());
    let result = android_compat::scan(
        &[path],
        &properties(&["accessibilityActions", "text", "uri"]),
    )
    .expect("scan");
    assert!(result.supported);
    assert_eq!(result.properties_found, 3);
    assert_eq!(result.events.get("press"), Some(&true));
    assert_eq!(result.events.get("change"), Some(&true));
    assert_eq!(
        result.methods.get("GuestHost.applyOps([B, int)"),
        Some(&true)
    );
    assert_eq!(result.methods.get("GuestHost event callback"), Some(&true));
    assert_eq!(result.methods.get("GuestHost.invoke([B)"), Some(&true));
    assert_eq!(
        result.methods.get("MainActivity.onActivityResult"),
        Some(&true)
    );
}

#[test]
fn reads_every_property_a_method_asks_for() {
    let wanted = BTreeSet::from(["text", "uri"]);
    let index = android_compat::parse_dex(&test_dex(), &wanted).expect("a dex");
    let asked: Vec<(&str, &str)> = index
        .registrations
        .iter()
        .map(|found| (found.method.as_str(), found.property.as_str()))
        .collect();

    assert_eq!(asked, [(FLAG_READER, "text"), (FLAG_READER, "uri")]);
}

#[test]
fn accepts_the_leyline_host_and_its_static_event_dispatch() {
    let directory = temporary("dex-leyline");
    let path = apk(
        &directory.0,
        "Leyline.apk",
        "classes.dex",
        dex_with(LEYLINE_GUEST_HOST, true),
    );
    let result = android_compat::scan(&[path], &properties(&["text"])).expect("scan");
    assert!(result.phoenix);
    assert_eq!(result.methods.get("GuestHost event callback"), Some(&true));
}

#[test]
fn rejects_missing_runtime_surface() {
    let directory = temporary("dex-missing");
    let mut dex = test_dex();
    let index = dex
        .windows(5)
        .position(|window| window == b"press")
        .expect("press");
    dex[index] = b'x';
    let path = apk(&directory.0, "Broken.apk", "classes.dex", dex);
    let result = android_compat::scan(
        &[path],
        &properties(&["accessibilityActions", "text", "uri"]),
    )
    .expect("scan");
    assert!(!result.supported);
    assert_eq!(result.events.get("press"), Some(&false));
    let path = apk(&directory.0, "Discord.apk", "classes.dex", test_dex());
    let result = android_compat::scan(
        &[path],
        &properties(&["accessibilityActions", "text", "missingProperty"]),
    )
    .expect("scan");
    assert!(!result.supported);
    assert_eq!(
        result.missing_properties,
        vec!["missingProperty".to_owned()]
    );
}

#[test]
fn combines_base_and_split_apks() {
    let directory = temporary("dex-splits");
    let base = apk(&directory.0, "Discord.apk", "classes.dex", test_dex());
    let split = apk(
        &directory.0,
        "config.arm64_v8a.apk",
        "classes2.dex",
        test_dex(),
    );
    let resources = apk(
        &directory.0,
        "config.xxhdpi.apk",
        "resources.arsc",
        Vec::new(),
    );
    let result = android_compat::scan(
        &[base, resources, split],
        &properties(&["accessibilityActions"]),
    )
    .expect("scan");
    assert!(result.supported);
    assert_eq!(result.apks.len(), 2);
    assert_eq!(result.dex_files.len(), 2);
}

fn registration(
    class: &str,
    method: &str,
    signature: &str,
    property: &str,
) -> android_compat::Registration {
    android_compat::Registration {
        class: class.into(),
        method: method.into(),
        signature: signature.into(),
        property: property.into(),
    }
}

fn kinds(entries: &[(&str, &[&str])]) -> BTreeMap<String, std::collections::BTreeSet<String>> {
    entries
        .iter()
        .map(|(name, kinds)| {
            (
                (*name).to_owned(),
                kinds.iter().map(|kind| (*kind).to_owned()).collect(),
            )
        })
        .collect()
}

#[test]
fn derives_property_kinds_from_registrars_and_typed_readers() {
    let registrar = "(Ljava/lang/String;Lkotlin/jvm/functions/Function2;)V";
    let mut registrations = vec![
        registration("Loh/r2;", "c", registrar, "accessibilityBusy"),
        registration("Loh/r2;", "c", registrar, "selectable"),
        registration("Loh/r2;", "i", registrar, "accessibilityHint"),
        registration("Loh/r2;", "z", registrar, "unanchored"),
        registration(
            "Lkotlin/jvm/internal/k;",
            "i",
            "(Ljava/lang/Object;Ljava/lang/String;)V",
            "bold",
        ),
    ];

    for property in ["bold", "italic", "strike", "underline", "animated"] {
        registrations.push(registration(
            "Loh/d4;",
            "b",
            "(Ljava/lang/String;)Z",
            property,
        ));
    }

    registrations.push(registration(
        "Loh/d4;",
        "c",
        "(Ljava/lang/String;D)D",
        "angle",
    ));
    registrations.push(registration(
        "Loh/d4;",
        "g",
        "(Ljava/lang/String;)Loh/d4;",
        "image",
    ));
    let names = properties(&[
        "selectable",
        "accessibilityHint",
        "unanchored",
        "bold",
        "angle",
        "image",
    ]);
    let derived = android_compat::property_kinds(&registrations, &names);
    assert_eq!(
        derived,
        kinds(&[
            ("accessibilityHint", &["string"]),
            ("angle", &["number"]),
            ("bold", &["boolean"]),
            ("image", &["object"]),
            ("selectable", &["boolean"]),
        ])
    );
}

#[test]
fn flags_only_disjoint_kinds_and_treats_dynamic_as_any() {
    let recorded = kinds(&[
        ("bold", &["boolean"]),
        ("uri", &["dynamic"]),
        ("color", &["dynamic", "number"]),
        ("gone", &["string"]),
    ]);

    let mut result = android_compat::AndroidCompat {
        supported: true,
        property_kinds: kinds(&[
            ("bold", &["number"]),
            ("uri", &["string"]),
            ("color", &["number"]),
        ]),
        ..Default::default()
    };

    android_compat::compare_kinds(&mut result, &recorded);
    assert_eq!(
        result.changed_property_kinds,
        vec!["bold: boolean -> number".to_owned()]
    );
    assert!(!result.supported);
}

#[test]
fn round_trips_the_recorded_kinds_file() {
    let derived = kinds(&[
        ("bold", &["boolean", "number"]),
        ("uri", &["string"]),
        ("unlisted", &["list"]),
    ]);
    let rendered =
        android_compat::render_recorded_kinds(&properties(&["uri", "bold", "text"]), &derived);
    assert_eq!(
        rendered,
        "bold = [\"boolean\", \"number\"]\nuri = [\"string\"]\n"
    );
    let parsed = android_compat::parse_recorded_kinds(&rendered).expect("parse");
    assert_eq!(
        parsed,
        kinds(&[("bold", &["boolean", "number"]), ("uri", &["string"])])
    );
}

#[test]
fn reports_selector_strings_discord_no_longer_has() {
    let directory = temporary("selector-strings");
    let path = directory.0.join("Discord.apk");
    let shared = astral_core::discord::strings::shared_id("QUESTS");
    write_zip(
        &path,
        &[
            ("classes.dex", test_dex()),
            ("assets/data/zstd-dict-1.zdict", b"astral".to_vec()),
            (
                "assets/data/rn-strings.json",
                br#"{"locales":{"en-GB":["a/en.jsona"]}}"#.to_vec(),
            ),
            (
                "res/raw/a_en.jsona",
                format!(r#"{{"{shared}":["Quests"]}}"#).into_bytes(),
            ),
        ],
    );
    let source = "patch({ label = \"Quests\", string = \"QUESTS\" })\npatch({ string = \"GONE\" })\nlocal string = \"lower\"";
    let wanted = selector_strings::used_in(source);
    assert_eq!(
        wanted,
        BTreeSet::from(["GONE".to_owned(), "QUESTS".to_owned()])
    );

    let file = std::fs::File::open(&path).expect("apk");
    let result = android_compat::scan_sources(
        vec![("Discord.apk".to_owned(), Box::new(file))],
        &properties(&["text"]),
        &android_compat::Used {
            strings: wanted,
            ..Default::default()
        },
    )
    .expect("scan");
    assert_eq!(result.missing_strings, ["GONE"]);
    assert!(result.supported);
    assert!(android_compat::report(&result).contains("`GONE`"));
}

#[test]
fn records_the_control_names_in_phoenix() {
    let directory = temporary("control-names");
    let path = directory.0.join("Discord.apk");
    write_zip(
        &path,
        &[
            ("classes.dex", test_dex()),
            (
                "lib/arm64-v8a/libapp.so",
                b"..message.content:.. dm.call".to_vec(),
            ),
        ],
    );
    let file = std::fs::File::open(&path).expect("apk");
    let result = android_compat::scan_sources(
        vec![("Discord.apk".to_owned(), Box::new(file))],
        &properties(&["text"]),
        &android_compat::Used {
            controls: ["message.content:", "threads.row:"]
                .map(str::to_owned)
                .into(),
            ..Default::default()
        },
    )
    .expect("scan");
    assert_eq!(
        result.used_controls,
        BTreeSet::from(["message.content:".to_owned()])
    );
}
