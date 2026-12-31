use std::path::{Path, PathBuf};
use std::time::SystemTime;

use plist::{Dictionary, Value};

use crate::attestation::{self, Attestation};
use crate::ipa;
use crate::ipa_groups::{self as groups, REQUIRED_EXTENSIONS};
use astral_base::refresh_task;
use astral_ipa_recipe::{EXTENSION, Recipe, SIGNATURE_EXTENSION};
use astral_signed_app::{Comparing, Comparison, release_key, signed_recipe};
use astral_tools_build::bundle_sign;
use astral_tools_build::curl::curl;
use astral_tools_build::files;
use astral_tools_build::flags::{Flags, environment};
use astral_tools_build::ipa_archive::{self as archive};
use astral_tools_build::repo::{self, strings};

const RECIPES: &str = "https://api.astral.llc/v1/recipes";
const USAGE: &str = "usage: astral sideload --ipa <IPA> --bundle-id <id> [--device <udid>] [--profile <mobileprovision>]\n       astral sideload inspect <IPA>";

#[derive(Clone, Default)]
pub struct Profile {
    pub path: PathBuf,
    pub name: String,
    pub expiration: Option<SystemTime>,
    pub devices: Vec<String>,
    pub certificates: Vec<Vec<u8>>,
    pub entitlements: Dictionary,
    pub team: Vec<String>,
}

fn texts(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_string)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

impl Profile {
    pub fn from_plist(path: PathBuf, values: &Dictionary) -> Profile {
        Profile {
            path,
            name: archive::text(values, "Name"),
            expiration: values
                .get("ExpirationDate")
                .and_then(Value::as_date)
                .map(SystemTime::from),
            devices: texts(values.get("ProvisionedDevices")),
            certificates: values
                .get("DeveloperCertificates")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_data)
                        .map(<[u8]>::to_vec)
                        .collect()
                })
                .unwrap_or_default(),
            entitlements: values
                .get("Entitlements")
                .and_then(Value::as_dictionary)
                .cloned()
                .unwrap_or_default(),
            team: texts(values.get("TeamIdentifier")),
        }
    }

    pub fn application_identifier(&self) -> String {
        archive::text(&self.entitlements, "application-identifier")
    }

    pub fn application_groups(&self) -> Vec<String> {
        texts(
            self.entitlements
                .get("com.apple.security.application-groups"),
        )
    }

    pub fn application_group(&self, bundle_id: &str) -> Option<String> {
        astral_app_group::choose(&self.application_groups(), bundle_id, |_| false)
            .map(str::to_owned)
    }

    pub fn covers(&self, bundle_id: &str, device: &str) -> bool {
        let Some(team) = self.team.first() else {
            return false;
        };

        if self
            .expiration
            .is_none_or(|expiration| SystemTime::now() > expiration)
        {
            return false;
        }

        let identifier = self.application_identifier();
        let pattern = identifier
            .strip_prefix(&format!("{team}."))
            .unwrap_or(&identifier);
        let matches = pattern == bundle_id
            || pattern
                .strip_suffix('*')
                .is_some_and(|prefix| bundle_id.starts_with(prefix));

        matches
            && self
                .devices
                .iter()
                .any(|provisioned| provisioned.eq_ignore_ascii_case(device))
    }

    fn team_id(&self) -> &str {
        self.team.first().map_or("", String::as_str)
    }
}

pub fn read_profile(path: &Path) -> Result<Profile, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let decoded = crate::keychain::decode_profile(&bytes)?;

    Ok(Profile::from_plist(
        path.to_owned(),
        &archive::read_plist(&decoded)?,
    ))
}

fn find_profile(bundle_id: &str, device: &str) -> Result<Profile, String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut matching: Vec<Profile> = [
        "Library/Developer/Xcode/UserData/Provisioning Profiles",
        "Library/MobileDevice/Provisioning Profiles",
    ]
    .iter()
    .flat_map(|folder| files::glob(&Path::new(&home).join(folder).join("*.mobileprovision")))
    .filter_map(|candidate| read_profile(&candidate).ok())
    .filter(|profile| profile.covers(bundle_id, device))
    .collect();

    if matching.is_empty() {
        return Err(format!(
            "no provisioning profile covers {bundle_id} on {device}; pass --profile"
        ));
    }

    matching.sort_by_key(|profile| profile.application_identifier().contains('*'));

    Ok(matching.swap_remove(0))
}

fn signing_identity(profile: &Profile) -> Result<crate::keychain::KeychainSigner, String> {
    crate::keychain::find_identity(&profile.certificates, profile.team_id())
}

fn entitlement_values(profile: &Profile, bundle_id: &str) -> Dictionary {
    let mut entitlements = profile.entitlements.clone();
    let team = profile.team_id();
    let identifier = format!("{team}.{bundle_id}");
    entitlements.insert(
        "application-identifier".into(),
        Value::String(identifier.clone()),
    );

    if let Some(Value::Array(groups)) = entitlements.get_mut("keychain-access-groups") {
        for group in groups.iter_mut() {
            if group.as_string().is_some_and(|text| text.ends_with('*')) {
                *group = Value::String(identifier.clone());
            }
        }
    }

    entitlements
}

fn edit_info(bundle: &Path, edit: impl FnOnce(&mut Dictionary)) -> Result<(), String> {
    let path = bundle.join("Info.plist");
    let data = std::fs::read(&path).map_err(|error| error.to_string())?;
    let mut values = archive::read_plist(&data)?;
    edit(&mut values);

    std::fs::write(
        &path,
        archive::write_plist(values, archive::is_binary_plist(&data))?,
    )
    .map_err(|error| error.to_string())
}

pub fn rename_background_tasks(values: &mut Dictionary, original_app_id: &str, bundle_id: &str) {
    let Some(Value::Array(tasks)) = values.get_mut(ipa::PERMITTED_TASKS) else {
        return;
    };

    for task in tasks {
        if let Some(renamed) = task
            .as_string()
            .and_then(|task| refresh_task::renamed(task, original_app_id, bundle_id))
        {
            *task = Value::String(renamed);
        }
    }
}

fn set_app_bundle_id(app: &Path, original_app_id: &str, bundle_id: &str) -> Result<(), String> {
    edit_info(app, |values| {
        rename_background_tasks(values, original_app_id, bundle_id);
        values.insert("CFBundleIdentifier".into(), Value::String(bundle_id.into()));
        archive::ensure_url_scheme(values, ipa::URL_SCHEME);
        values.remove("UISupportedDevices");
    })
}

fn bundle_identifier(bundle: &Path) -> Result<String, String> {
    let identifier = archive::text(
        &archive::read_plist_file(&bundle.join("Info.plist"))?,
        "CFBundleIdentifier",
    );

    if identifier.is_empty() {
        return Err(format!(
            "bundle has no CFBundleIdentifier: {}",
            bundle.display()
        ));
    }

    Ok(identifier)
}

pub fn extension_bundle_id(
    original_app_id: &str,
    target_app_id: &str,
    extension_id: &str,
) -> Result<String, String> {
    match extension_id.strip_prefix(original_app_id) {
        Some(suffix) if suffix.starts_with('.') => Ok(format!("{target_app_id}{suffix}")),
        _ => Err(format!(
            "extension bundle identifier {extension_id:?} is not nested under {original_app_id:?}"
        )),
    }
}

fn base_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn check_extension_profile(
    profile: &Profile,
    extension: &Profile,
    bundle_id: &str,
    target: &str,
    own: bool,
) -> Result<(), String> {
    if profile.team.is_empty()
        || extension.team.is_empty()
        || profile.team_id() != extension.team_id()
    {
        return Err(format!(
            "provisioning profile for extension {target} must use the app's team"
        ));
    }

    if own {
        return Ok(());
    }

    let app_group = profile.application_group(bundle_id);

    if extension.application_group(bundle_id) != app_group {
        let app_group = app_group.unwrap_or_default();
        return Err(format!(
            "provisioning profile for extension {target} must use the app's application group {app_group:?}"
        ));
    }

    let app_groups = profile.application_groups();

    for group in extension.application_groups() {
        if !app_groups.contains(&group) {
            return Err(format!(
                "provisioning profile for extension {target} adds app group {group:?} that the app does not have"
            ));
        }
    }

    Ok(())
}

struct Signing<'a> {
    app: &'a Path,
    original_app_id: &'a str,
    bundle_id: &'a str,
    profile: &'a Profile,
    device: &'a str,
}

fn sign_extensions(signing: &Signing) -> Result<(), String> {
    let bundles = groups::extension_bundles(signing.app)?;
    let needs_group = bundles
        .iter()
        .any(|bundle| !groups::is_own_extension(&base_name(bundle)));

    if needs_group
        && signing
            .profile
            .application_group(signing.bundle_id)
            .is_none()
    {
        return Err("the app provisioning profile has no application group entitlement for Discord's extensions".into());
    }

    for bundle in bundles {
        let name = base_name(&bundle);
        let target = extension_bundle_id(
            signing.original_app_id,
            signing.bundle_id,
            &bundle_identifier(&bundle)?,
        )?;

        let profile = if signing.profile.covers(&target, signing.device) {
            signing.profile.clone()
        } else {
            find_profile(&target, signing.device)?
        };

        check_extension_profile(
            signing.profile,
            &profile,
            signing.bundle_id,
            &target,
            groups::is_own_extension(&name),
        )?;
        let identity = signing_identity(&profile)?;
        edit_info(&bundle, |values| {
            values.insert("CFBundleIdentifier".into(), Value::String(target.clone()));
        })?;
        files::copy(&profile.path, &bundle.join("embedded.mobileprovision"))?;
        let entitlements = entitlement_values(&profile, &target);
        bundle_sign::sign_bundle(&bundle, &identity, Some(&entitlements))?;
    }

    Ok(())
}

fn wire(
    source: &Path,
    injected: bool,
    source_entries: &[String],
    work: &Path,
) -> Result<PathBuf, String> {
    let remap = groups::build_group_remap(work)?;
    let wired = work.join("wired.ipa");
    files::copy(source, &wired)?;
    groups::add_extension_manifest(&wired, source_entries, &REQUIRED_EXTENSIONS)
        .map_err(|error| format!("recording signed app extension requirements failed: {error}"))?;

    if injected {
        let extension = ipa::build_open_in_astral(work, &ipa::host_app(&wired)?)?;
        groups::add_open_in_astral(&wired, &extension)?;
    }

    groups::add_group_remap(&wired, &remap, astral_tools_build::ipa_inject::sign_ad_hoc)?;
    groups::validate_ipa_group_wiring(&wired)?;

    Ok(wired)
}

fn report_attestation(ipa: &Path) -> Result<(), String> {
    match attestation::check(ipa)? {
        Attestation::Verified => println!(
            "{} was built by {}'s {}",
            ipa.display(),
            attestation::REPOSITORY,
            attestation::WORKFLOW
        ),
        Attestation::Missing => eprintln!(
            "{} is not a published astral release build; sideloading it anyway",
            ipa.display()
        ),
        Attestation::Unchecked(reason) => {
            eprintln!("Could not check the IPA's attestation, sideloading it anyway: {reason}");
        }
    }

    Ok(())
}

fn stored(name: &str) -> Option<Vec<u8>> {
    curl(&[], &["--fail", &format!("{RECIPES}/{name}")]).ok()
}

fn recipe(ipa: &str) -> Option<Recipe> {
    let recipe = stored(&format!("{ipa}{EXTENSION}"))?;
    let signature = stored(&format!("{ipa}{EXTENSION}{SIGNATURE_EXTENSION}"))?;

    signed_recipe(
        release_key(),
        ipa,
        &recipe,
        &String::from_utf8_lossy(&signature),
    )
}

fn compared(path: &str, version: &str) -> Result<Option<Comparison>, String> {
    let recipes: Vec<Recipe> = [
        format!("astral-{version}.ipa"),
        format!("astral-{version}-slim.ipa"),
    ]
    .iter()
    .filter_map(|ipa| recipe(ipa))
    .collect();

    if recipes.is_empty() {
        return Ok(None);
    }

    let file = std::fs::File::open(path).map_err(|error| format!("{path}: {error}"))?;

    Comparing::with(recipes).go_on(file).map(Some)
}

fn print_comparison(version: &str, comparison: Option<&Comparison>) {
    let Some(comparison) = comparison else {
        println!("astral {version} can't be compared, because its recipe isn't stored.");
        return;
    };

    if comparison.is_only_signed_again() {
        println!("This is astral {version}, only signed again.");
    }

    for change in &comparison.changed {
        println!("Changed: {}: {}", change.file, change.how.join(", "));
    }

    for (what, files) in [
        ("Added", &comparison.added),
        ("Missing", &comparison.missing),
    ] {
        for file in files {
            println!("{what}: {file}");
        }
    }
}

fn inspect(path: &str) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|error| format!("{path}: {error}"))?;
    let report = astral_signed_app::inspect(file, astral_signed_app::inspect::now())?;
    println!(
        "{} {} ({}){}",
        report.name,
        report.version,
        report.bundle_id,
        report
            .team
            .map(|team| format!(", signed by {team}"))
            .unwrap_or_default()
    );

    for finding in &report.findings {
        println!("{:?}: {}. {}", finding.level, finding.title, finding.detail);
    }

    if let Some(version) = &report.astral {
        print_comparison(version, compared(path, version)?.as_ref());
    }

    if report
        .findings
        .iter()
        .any(|finding| finding.level == astral_signed_app::Level::Stops)
    {
        Err("this app won't install or open like this".into())
    } else {
        Ok(())
    }
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    if let [command, path] = arguments
        && command == "inspect"
    {
        return inspect(path);
    }

    let flags = Flags::new("sideload")
        .string("device", &environment("DEVICE"))
        .string("ipa", "")
        .string("bundle-id", "")
        .string("profile", "")
        .parse(arguments)?;
    let (device, bundle_id, profile_path) = (
        flags.get("device"),
        flags.get("bundle-id"),
        flags.get("profile"),
    );
    let ipa_path = PathBuf::from(flags.get("ipa"));

    if ipa_path.as_os_str().is_empty() || bundle_id.is_empty() {
        return Err(USAGE.into());
    }

    if device.is_empty() {
        return Err("set --device or DEVICE to the test device UDID".into());
    }

    let profile = if profile_path.is_empty() {
        find_profile(&bundle_id, &device)?
    } else {
        read_profile(Path::new(&profile_path))?
    };

    if !profile.covers(&bundle_id, &device) {
        return Err(format!(
            "provisioning profile {} does not cover {bundle_id} on {device}",
            profile.name
        ));
    }

    let identity = signing_identity(&profile)?;
    let work = repo::scratch()?;
    let injected = ipa::loads_astral(&ipa_path)?;
    let source_entries = archive::entries(&ipa_path)?;

    let source = if injected {
        report_attestation(&ipa_path)?;
        ipa_path
    } else {
        let built = work.0.join("astral.ipa");
        ipa::build(
            &std::path::absolute(&ipa_path).map_err(|error| error.to_string())?,
            &crate::device::newest_deb()?,
            &[(built.clone(), false)],
            "",
            None,
            false,
        )?;
        built
    };

    let wired = wire(&source, injected, &source_entries, &work.0)?;
    let extracted = work.0.join("extracted");
    files::unzip(&wired, &extracted)?;
    let apps = files::glob(&extracted.join("Payload/*.app"));

    let [app] = apps.as_slice() else {
        return Err("the IPA has no single Payload/*.app".into());
    };

    for folder in ["Watch", "Extensions"] {
        let _ = std::fs::remove_dir_all(app.join(folder));
    }

    let original_app_id = bundle_identifier(app)?;
    set_app_bundle_id(app, &original_app_id, &bundle_id)?;
    sign_extensions(&Signing {
        app,
        original_app_id: &original_app_id,
        bundle_id: &bundle_id,
        profile: &profile,
        device: &device,
    })?;
    files::copy(&profile.path, &app.join("embedded.mobileprovision"))?;
    let entitlements = entitlement_values(&profile, &bundle_id);
    bundle_sign::sign_bundle(app, &identity, Some(&entitlements))?;
    groups::validate_signed_extensions(app)?;
    groups::validate_signed_group_wiring(app)?;
    repo::run(
        &work.0,
        "xcrun",
        &strings(&[
            "devicectl",
            "device",
            "install",
            "app",
            "--device",
            &device,
            &repo::text(app),
        ]),
    )?;
    println!(
        "installed {bundle_id} on {device}, signed with {}",
        profile.name
    );

    Ok(())
}
