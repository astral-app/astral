use std::io::{Cursor, Write};

use astral_signed_app::{Level, PartialFile, Report, Step, inspect, step};
use plist::{Dictionary, Value};

const NOW: u64 = 1_800_000_000;
const DAY: u64 = 24 * 60 * 60;
const APP: &str = "Payload/Discord.app/";
const SHARE: &str = "Share.appex";

struct Signed {
    id: &'static str,
    groups: &'static [&'static str],
    profile_id: &'static str,
    expires: u64,
}

const APP_SIGNATURE: Signed = Signed {
    id: "com.example.discord",
    groups: &["group.example"],
    profile_id: "TEAM.com.example.*",
    expires: NOW + 6 * DAY,
};

fn xml(values: Dictionary) -> Vec<u8> {
    let mut out = Vec::new();
    Value::Dictionary(values).to_writer_xml(&mut out).unwrap();
    out
}

fn dictionary(entries: &[(&str, Value)]) -> Dictionary {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()))
        .collect()
}

fn blob(magic: u32, body: &[u8]) -> Vec<u8> {
    let mut out = magic.to_be_bytes().to_vec();
    out.extend((body.len() as u32 + 8).to_be_bytes());
    out.extend(body);
    out
}

fn program(signed: &Signed, library: &str) -> Vec<u8> {
    let entitlements = blob(
        0xfade_7171,
        &xml(dictionary(&[
            (
                "application-identifier",
                format!("TEAM.{}", signed.id).into(),
            ),
            (
                "com.apple.security.application-groups",
                Value::Array(signed.groups.iter().map(|group| (*group).into()).collect()),
            ),
        ])),
    );
    let certificate = blob(0xfade_0b01, b"cms");
    let mut signature = 0xfade_0cc0_u32.to_be_bytes().to_vec();
    signature.extend((28 + entitlements.len() as u32 + certificate.len() as u32).to_be_bytes());
    signature.extend(2_u32.to_be_bytes());
    signature.extend([5_u32.to_be_bytes(), 28_u32.to_be_bytes()].concat());
    signature.extend(0x1_0000_u32.to_be_bytes());
    signature.extend((28 + entitlements.len() as u32).to_be_bytes());
    signature.extend(entitlements);
    signature.extend(certificate);

    let mut name = library.as_bytes().to_vec();
    name.resize((library.len() + 8) & !7, 0);
    let mut loads = [0xc_u32, 24 + name.len() as u32, 24, 0, 0, 0]
        .map(u32::to_le_bytes)
        .concat();
    loads.extend(name);
    let start = 32 + loads.len() as u32 + 16;
    loads.extend(
        [0x1d, 16, start, signature.len() as u32]
            .map(u32::to_le_bytes)
            .concat(),
    );
    let mut out = [
        0xfeed_facf_u32,
        0x0100_000c,
        0,
        2,
        2,
        loads.len() as u32,
        0,
        0,
    ]
    .map(u32::to_le_bytes)
    .concat();
    out.extend(loads);
    out.extend(signature);
    out
}

fn profile(signed: &Signed) -> Vec<u8> {
    let expires = std::time::UNIX_EPOCH + std::time::Duration::from_secs(signed.expires);
    let values = dictionary(&[
        ("TeamName", "Example".into()),
        ("ExpirationDate", Value::Date(expires.into())),
        (
            "Entitlements",
            Value::Dictionary(dictionary(&[(
                "application-identifier",
                signed.profile_id.into(),
            )])),
        ),
    ]);
    [b"\x30\x82cms".to_vec(), xml(values), b"\0tail".to_vec()].concat()
}

fn bundle(files: &mut Vec<(String, Vec<u8>)>, folder: &str, signed: &Signed, library: &str) {
    let info = dictionary(&[
        ("CFBundleIdentifier", signed.id.into()),
        ("CFBundleExecutable", "Program".into()),
        ("CFBundleName", "Discord".into()),
    ]);
    files.push((format!("{folder}Info.plist"), xml(info)));
    files.push((format!("{folder}Program"), program(signed, library)));
    files.push((format!("{folder}embedded.mobileprovision"), profile(signed)));
}

fn ipa(app: &Signed, extensions: &[(&str, &Signed)]) -> Vec<u8> {
    let mut files = vec![
        (format!("{APP}Frameworks/astral.dylib"), vec![0; 64]),
        (
            format!("{APP}AstralExtensions.toml"),
            b"extensions = [\"Share.appex\"]".to_vec(),
        ),
    ];
    bundle(&mut files, APP, app, "@rpath/astral.dylib");

    for (name, signed) in extensions {
        bundle(&mut files, &format!("{APP}PlugIns/{name}/"), signed, "x");
    }

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));

    for (name, data) in files {
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&data).unwrap();
    }

    writer.finish().unwrap().into_inner()
}

fn share() -> Signed {
    Signed {
        id: "com.example.discord.Share",
        ..APP_SIGNATURE
    }
}

fn titles(report: &Report) -> Vec<(Level, &str)> {
    report
        .findings
        .iter()
        .map(|finding| (finding.level, finding.title.as_str()))
        .collect()
}

fn checked(app: &Signed, extensions: &[(&str, &Signed)]) -> Report {
    inspect(Cursor::new(ipa(app, extensions)), NOW).unwrap()
}

#[test]
fn a_complete_app_has_nothing_missing() {
    let report = checked(&APP_SIGNATURE, &[(SHARE, &share())]);
    assert_eq!(titles(&report), [(Level::Good, "Nothing missing")]);
    assert_eq!(report.team.as_deref(), Some("Example"));
}

#[test]
fn dropped_extensions_and_groups_are_named() {
    let app = Signed {
        groups: &[],
        ..APP_SIGNATURE
    };

    assert_eq!(
        titles(&checked(&app, &[])),
        [
            (Level::Loses, "No shared storage"),
            (Level::Loses, "Extensions were removed"),
        ]
    );
}

#[test]
fn only_discords_own_extensions_need_a_shared_group() {
    let share = Signed {
        groups: &[],
        ..share()
    };

    let safari = Signed {
        id: "com.example.discord.OpenInAstral",
        groups: &[],
        ..APP_SIGNATURE
    };

    let report = checked(
        &APP_SIGNATURE,
        &[("OpenInAstral.appex", &safari), (SHARE, &share)],
    );
    assert_eq!(
        titles(&report),
        [(Level::Loses, "Some extensions can't reach the app")]
    );
    assert!(report.findings[0].detail.starts_with("Share got"));

    let healthy = checked(
        &APP_SIGNATURE,
        &[("OpenInAstral.appex", &safari), (SHARE, &self::share())],
    );
    assert_eq!(titles(&healthy), [(Level::Good, "Nothing missing")]);
}

#[test]
fn what_the_iphone_refuses_comes_first() {
    let app = Signed {
        expires: NOW - DAY,
        profile_id: "TEAM.com.other",
        ..APP_SIGNATURE
    };

    let stray = Signed {
        id: "com.hammerandchisel.discord.Share",
        groups: &["group.other"],
        ..APP_SIGNATURE
    };

    assert_eq!(
        titles(&checked(&app, &[(SHARE, &stray)])),
        [
            (Level::Stops, "The certificate is for another app"),
            (Level::Stops, "The signature has run out"),
            (Level::Stops, "An extension has the wrong ID"),
            (Level::Loses, "Some extensions can't reach the app"),
        ]
    );
}

#[test]
fn a_file_that_arrives_in_parts_gives_the_same_answer() {
    let data = ipa(&APP_SIGNATURE, &[]);
    let file = PartialFile::new(data.len() as u64);

    let report = loop {
        match step(&file, NOW) {
            Step::Wants(wanted) => {
                let start = wanted.offset as usize;
                file.supply(
                    wanted.offset,
                    data[start..start + wanted.length as usize].to_vec(),
                );
            }
            Step::Report(report) => break report,
            Step::Failed(problem) => panic!("{problem}"),
        }
    };

    assert_eq!(report, checked(&APP_SIGNATURE, &[]));
    let nonsense = PartialFile::new(4);
    nonsense.supply(0, b"nope".to_vec());
    assert!(matches!(step(&nonsense, NOW), Step::Failed(_)));
}
