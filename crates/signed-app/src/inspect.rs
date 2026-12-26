use std::io::{Read, Seek};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use plist::{Dictionary, Value};
use serde::Serialize;

use crate::executable::{self, Executable};

const DISCORD_ID: &str = "com.hammerandchisel.discord";
const APP_GROUPS: &str = "com.apple.security.application-groups";
const APPLICATION_ID: &str = "application-identifier";
const LIBRARY: &str = "astral.dylib";
const DAY: u64 = 24 * 60 * 60;
const SOON: u64 = 2 * DAY;
const MANIFEST: &str = "AstralExtensions.toml";
const PURPOSES: [(&str, &str); 4] = [
    ("Share.appex", "sharing to Discord from other apps"),
    ("OpenInAstral.appex", "opening Discord links from Safari"),
    ("BroadcastUpload.appex", "sharing your screen"),
    ("LockscreenWidget.appex", "lock screen widgets"),
];

/// How bad a finding is for the person who installs the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Stops,
    Loses,
    Good,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub level: Level,
    pub title: String,
    pub detail: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    pub name: String,
    pub version: String,
    pub bundle_id: String,
    pub signed: bool,
    pub team: Option<String>,
    pub expires: Option<u64>,
    pub findings: Vec<Finding>,
}

struct Bundle {
    name: String,
    info: Dictionary,
    executable: Executable,
    profile: Option<Dictionary>,
}

impl Report {
    fn note(&mut self, level: Level, title: &str, detail: impl Into<String>) {
        self.findings.push(Finding {
            level,
            title: title.to_owned(),
            detail: detail.into(),
        });
    }
}

fn text(values: &Dictionary, key: &str) -> String {
    values
        .get(key)
        .and_then(Value::as_string)
        .unwrap_or_default()
        .to_owned()
}

fn texts(values: &Dictionary, key: &str) -> Vec<String> {
    values
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_string)
        .map(str::to_owned)
        .collect()
}

fn dictionary(data: &[u8]) -> Option<Dictionary> {
    Value::from_reader(std::io::Cursor::new(data))
        .ok()?
        .into_dictionary()
}

/// The property list inside a provisioning profile, which Apple wraps in a signature.
fn profile_values(data: &[u8]) -> Option<Dictionary> {
    let find = |needle: &[u8]| data.windows(needle.len()).position(|part| part == needle);
    let start = find(b"<?xml")?;
    let end = find(b"</plist>")? + b"</plist>".len();

    dictionary(data.get(start..end)?)
}

impl Bundle {
    fn id(&self) -> String {
        text(&self.info, "CFBundleIdentifier")
    }

    fn profile_entitlements(&self) -> Dictionary {
        self.profile
            .as_ref()
            .and_then(|profile| profile.get("Entitlements"))
            .and_then(Value::as_dictionary)
            .cloned()
            .unwrap_or_default()
    }

    fn is_signed(&self) -> bool {
        self.executable.has_certificate
            && (self.profile.is_some()
                || !text(&self.executable.entitlements, APPLICATION_ID).is_empty())
    }

    fn groups(&self) -> Vec<String> {
        texts(&self.executable.entitlements, APP_GROUPS)
    }

    fn expires(&self) -> Option<u64> {
        let date: SystemTime = self
            .profile
            .as_ref()?
            .get("ExpirationDate")?
            .as_date()?
            .into();
        date.duration_since(UNIX_EPOCH)
            .ok()
            .map(|since| since.as_secs())
    }

    /// Whether the profile lets an app with this bundle ID run.
    fn is_covered(&self) -> bool {
        let entitlements = self.profile_entitlements();
        let allowed = text(&entitlements, APPLICATION_ID);
        let Some((_, pattern)) = allowed.split_once('.') else {
            return true;
        };
        let id = self.id();

        pattern
            .strip_suffix('*')
            .map_or(pattern == id, |prefix| id.starts_with(prefix))
    }
}

struct Archive<R>(zip::ZipArchive<R>);

impl<R: Read + Seek> Archive<R> {
    fn read(&mut self, name: &str) -> Result<Vec<u8>, String> {
        let mut entry = self
            .0
            .by_name(name)
            .map_err(|error| format!("{name}: {error}"))?;
        let mut data = Vec::new();
        entry
            .read_to_end(&mut data)
            .map_err(|error| format!("{name}: {error}"))?;

        Ok(data)
    }

    fn has(&self, name: &str) -> bool {
        self.0.index_for_name(name).is_some()
    }

    fn bundle(&mut self, folder: &str) -> Result<Bundle, String> {
        let info = dictionary(&self.read(&format!("{folder}Info.plist"))?)
            .ok_or_else(|| format!("{folder}Info.plist can't be read"))?;
        let program = format!("{folder}{}", text(&info, "CFBundleExecutable"));
        let executable = executable::read(&self.read(&program)?)
            .ok_or_else(|| format!("{program} isn't an iPhone program"))?;
        let profile = format!("{folder}embedded.mobileprovision");
        let profile = if self.has(&profile) {
            profile_values(&self.read(&profile)?)
        } else {
            None
        };

        Ok(Bundle {
            name: folder
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_owned(),
            info,
            executable,
            profile,
        })
    }

    fn names(&self) -> Vec<String> {
        self.0
            .file_names()
            .filter_map(Result::ok)
            .map(|name| name.into_owned())
            .collect()
    }

    fn app_folder(&self) -> Result<String, String> {
        self.names()
            .iter()
            .find_map(|name| {
                let app = name.strip_prefix("Payload/")?.strip_suffix("/Info.plist")?;
                (app.ends_with(".app") && !app.contains('/')).then(|| format!("Payload/{app}/"))
            })
            .ok_or_else(|| "This file holds no iPhone app.".to_owned())
    }

    fn extension_folders(&self, app: &str) -> Vec<String> {
        let plugins = format!("{app}PlugIns/");
        let mut folders: Vec<String> = self
            .names()
            .iter()
            .filter_map(|name| {
                let folder = name.strip_suffix("Info.plist")?;
                let extension = folder.strip_prefix(&plugins)?.strip_suffix(".appex/")?;
                (!extension.contains('/')).then(|| folder.to_owned())
            })
            .collect();
        folders.sort();
        folders
    }
}

fn check_astral(report: &mut Report, app: &Bundle, has_library: bool) {
    let loads = app
        .executable
        .libraries
        .iter()
        .any(|library| library.ends_with(LIBRARY));

    if !has_library {
        report.note(
            Level::Stops,
            "astral isn't in this app",
            "The signer left astral out, or this is a plain Discord. Sign the file from the astral release again.",
        );
    } else if !loads {
        report.note(
            Level::Stops,
            "Discord doesn't load astral",
            "astral's file is there, but the app no longer opens it. Sign the original file again without other tweaks.",
        );
    }
}

fn check_signature(report: &mut Report, app: &Bundle, now: u64) {
    if app.executable.is_encrypted {
        report.note(
            Level::Stops,
            "This app is still locked to the App Store",
            "It closes right after opening on any phone it wasn't bought for.",
        );
    }

    if !report.signed {
        report.note(
            Level::Stops,
            "Not signed yet",
            "An iPhone only installs it once a tool such as SideStore, AltStore or Feather has signed it. Check the file again after that.",
        );
        return;
    }

    if !app.is_covered() {
        report.note(
            Level::Stops,
            "The certificate is for another app",
            format!(
                "Its profile doesn't cover {}, so the iPhone refuses to install it.",
                app.id()
            ),
        );
    }

    match app.expires() {
        Some(end) if end <= now => report.note(
            Level::Stops,
            "The signature has run out",
            "Sign the app again. Discord won't open until then.",
        ),
        Some(end) if end - now < SOON => report.note(
            Level::Loses,
            "The signature runs out within two days",
            "Refresh the app soon, or it stops opening.",
        ),
        _ => {}
    }
}

fn check_groups(report: &mut Report, app: &Bundle, extensions: &[Bundle]) {
    let groups = app.groups();

    if groups.is_empty() {
        report.note(
            Level::Loses,
            "No shared storage",
            "The signer gave the app no app group. Sharing to Discord from other apps can't reach your account.",
        );
        return;
    }

    let apart: Vec<&str> = extensions
        .iter()
        .filter(|extension| {
            !extension
                .groups()
                .iter()
                .any(|group| groups.contains(group))
        })
        .map(|extension| extension.name.trim_end_matches(".appex"))
        .collect();

    if !apart.is_empty() {
        report.note(
            Level::Loses,
            "Some extensions can't reach the app",
            format!(
                "{} got no app group in common with Discord, so what they do won't work.",
                apart.join(", ")
            ),
        );
    }
}

fn check_extensions(report: &mut Report, app: &Bundle, extensions: &[Bundle], released: &str) {
    let lost: Vec<&str> = PURPOSES
        .iter()
        .filter(|(name, _)| released.contains(name))
        .filter(|(name, _)| !extensions.iter().any(|extension| extension.name == *name))
        .map(|(_, purpose)| *purpose)
        .collect();

    if !lost.is_empty() {
        report.note(
            Level::Loses,
            "Extensions were removed",
            format!(
                "These won't work: {}. Choose to keep app extensions when you sign.",
                lost.join(", ")
            ),
        );
    }

    let prefix = format!("{}.", app.id());

    for extension in extensions {
        let id = extension.id();

        if !id.starts_with(&prefix) {
            report.note(
                Level::Stops,
                "An extension has the wrong ID",
                format!("{} is called {id}, but it has to start with {prefix} or the iPhone refuses the app.", extension.name),
            );
        } else if report.signed && !extension.is_signed() {
            report.note(
                Level::Stops,
                "An extension isn't signed",
                format!(
                    "{} has no valid signature, so the iPhone refuses the app.",
                    extension.name
                ),
            );
        } else if report.signed && !extension.is_covered() {
            report.note(
                Level::Stops,
                "An extension has the wrong profile",
                format!("The profile in {} is for another app.", extension.name),
            );
        }
    }
}

/// Reads an `.ipa` and says what will and won't work once it is installed.
pub fn inspect(file: impl Read + Seek, now: u64) -> Result<Report, String> {
    let archive =
        zip::ZipArchive::new(file).map_err(|error| format!("This isn't an .ipa file: {error}"))?;
    let mut archive = Archive(archive);
    let folder = archive.app_folder()?;
    let app = archive.bundle(&folder)?;
    let extensions = archive
        .extension_folders(&folder)
        .iter()
        .map(|folder| archive.bundle(folder))
        .collect::<Result<Vec<_>, _>>()?;
    let manifest = format!("{folder}{MANIFEST}");
    let has_library = archive.has(&format!("{folder}Frameworks/{LIBRARY}"));
    let team = app
        .profile
        .as_ref()
        .map(|profile| text(profile, "TeamName"))
        .filter(|team| !team.is_empty());

    let mut report = Report {
        name: ["CFBundleDisplayName", "CFBundleName"]
            .into_iter()
            .map(|key| text(&app.info, key))
            .find(|name| !name.is_empty())
            .unwrap_or_default(),
        version: text(&app.info, "CFBundleShortVersionString"),
        bundle_id: app.id(),
        signed: app.is_signed(),
        team,
        expires: app.expires(),
        findings: Vec::new(),
    };
    check_astral(&mut report, &app, has_library);
    check_signature(&mut report, &app, now);

    if report.signed {
        check_groups(&mut report, &app, &extensions);
    }

    let released = archive
        .has(&manifest)
        .then(|| archive.read(&manifest))
        .transpose()?
        .unwrap_or_default();
    check_extensions(
        &mut report,
        &app,
        &extensions,
        &String::from_utf8_lossy(&released),
    );

    if report.signed && report.bundle_id == DISCORD_ID {
        report.note(
            Level::Loses,
            "It replaces the normal Discord",
            "It has the same ID as the App Store app, so the two can't be installed side by side.",
        );
    }

    if report.findings.is_empty() {
        report.note(
            Level::Good,
            "Nothing missing",
            "astral, its extensions and the shared storage are all in place.",
        );
    }

    report.findings.sort_by_key(|finding| finding.level as u8);

    Ok(report)
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs()
}
