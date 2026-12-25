use crate::support;

use std::path::Path;

use astral_core::plugins::packs::{
    AstralPacksHandle, astral_packs_emoji_url, astral_packs_font_faces, astral_packs_icon_path,
    astral_packs_list, astral_packs_open, astral_packs_select,
};

use astral_core::plugins::signatures::{signed_files, verify, verify_directory};

use astral_core::plugins::themes::{
    astral_themes_import_unbound, astral_themes_list, astral_themes_select,
};

use astral_core::plugins::trace::{
    AstralPreviousSession, astral_trace_close, astral_trace_enter, astral_trace_leave,
    astral_trace_open, astral_trace_set_running, note_environment, note_version, previous_versions,
    set_away,
};

use astral_core::settings::store::AstralSettingsHandle;
use astral_core::support::bridge::{AstralRustString, take};
use astral_core::support::crypto::{hex, sha256};
use serde_json::{Value, json};
use support::{configure_pages, on_page, reset_pages, setting_flag, settings, signing, write};

const PACK_ICONS: core::ffi::c_int = 0;
const PACK_EMOJI: core::ffi::c_int = 1;
const PACK_FONTS: core::ffi::c_int = 2;
const PACK_SOUNDS: core::ffi::c_int = 3;
const SURFACE_TEXT: usize = 1;
const SIX_HOURS: i64 = 6 * 60 * 60;

fn text(string: AstralRustString) -> String {
    String::from_utf8_lossy(&take(string)).into_owned()
}

fn json_of(string: AstralRustString) -> Value {
    serde_json::from_slice(&take(string)).unwrap_or(Value::Null)
}

struct Packs(*mut AstralPacksHandle);

impl Packs {
    fn open(settings: *const AstralSettingsHandle, local: &Path, bundled: &Path) -> Packs {
        let (local, bundled) = (
            local.to_string_lossy().into_owned(),
            bundled.to_string_lossy().into_owned(),
        );

        Packs(unsafe {
            astral_packs_open(
                settings,
                local.as_ptr().cast(),
                local.len(),
                bundled.as_ptr().cast(),
                bundled.len(),
            )
        })
    }

    fn list(&self, kind: core::ffi::c_int) -> Value {
        json_of(unsafe { astral_packs_list(self.0, kind) })
    }

    fn select(&self, kind: core::ffi::c_int, identifier: &str) -> bool {
        unsafe {
            astral_packs_select(self.0, kind, identifier.as_ptr().cast(), identifier.len()) != 0
        }
    }

    fn emoji(&self, codepoints: &str) -> String {
        text(unsafe {
            astral_packs_emoji_url(self.0, codepoints.as_ptr().cast(), codepoints.len())
        })
    }

    fn fonts(&self) -> Value {
        json_of(unsafe { astral_packs_font_faces(self.0) })
    }

    fn icon(&self, name: &str) -> String {
        text(unsafe { astral_packs_icon_path(self.0, name.as_ptr().cast(), name.len()) })
    }
}

struct Themes {
    settings: *const AstralSettingsHandle,
    local: String,
    bundled: String,
}

impl Themes {
    fn select(&self, identifier: &str) -> Value {
        json_of(unsafe {
            astral_themes_select(
                self.settings,
                self.local.as_ptr().cast(),
                self.local.len(),
                self.bundled.as_ptr().cast(),
                self.bundled.len(),
                identifier.as_ptr().cast(),
                identifier.len(),
            )
        })
    }

    fn list(&self) -> Value {
        json_of(unsafe {
            astral_themes_list(
                self.local.as_ptr().cast(),
                self.local.len(),
                self.bundled.as_ptr().cast(),
                self.bundled.len(),
            )
        })
    }

    fn import(&self, source: &str) -> Option<String> {
        let fallback = "fallback";
        let error = take(unsafe {
            astral_themes_import_unbound(
                self.settings,
                self.local.as_ptr().cast(),
                self.local.len(),
                self.bundled.as_ptr().cast(),
                self.bundled.len(),
                source.as_ptr().cast(),
                source.len(),
                fallback.as_ptr().cast(),
                fallback.len(),
            )
        });

        (!error.is_empty()).then(|| String::from_utf8_lossy(&error).into_owned())
    }

    fn active(&self) -> String {
        unsafe { astral_core::settings::store::store(self.settings) }
            .and_then(|mut store| store.get_string("astral", "theme"))
            .unwrap_or_else(|| "discord".to_owned())
    }
}

fn colors(style: &Value, key: &str) -> Vec<u64> {
    style[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .collect()
}

fn sound_packs(work: &Path) {
    let (bundled, local) = (work.join("sounds/bundled"), work.join("sounds/local"));
    write(
        &local.join("sound-packs/retro/manifest.toml"),
        "id = 'retro'\nname = 'Retro'\nvolume = 0.5\n",
    );
    write(&local.join("sound-packs/retro/sounds/message1.mp3"), "mp3");
    write(&local.join("sound-packs/retro/sounds/ring.wav"), "wav");
    write(&local.join("sound-packs/retro/sounds/notes.txt"), "text");
    let handle = settings(&local);
    let packs = Packs::open(handle, &local, &bundled);
    let listed = packs.list(PACK_SOUNDS);

    assert_eq!(listed[0]["id"], "discord");
    assert_eq!(listed[1]["id"], "retro");
    assert_eq!(listed[1]["count"], 3);
    assert_eq!(
        astral_core::plugins::packs::sound_file(packs.0, "message1"),
        None
    );
    assert!(packs.select(PACK_SOUNDS, "retro"));

    let (file, volume) = astral_core::plugins::packs::sound_file(packs.0, "message1").unwrap();
    assert!(file.ends_with("sound-packs/retro/sounds/message1.mp3"));
    assert_eq!(volume, 0.5);
    assert!(
        astral_core::plugins::packs::sound_file(packs.0, "ring")
            .is_some_and(|(file, _)| file.ends_with("ring.wav"))
    );
    assert_eq!(
        astral_core::plugins::packs::sound_file(packs.0, "notes"),
        None
    );
    assert_eq!(
        astral_core::plugins::packs::sound_file(packs.0, "../retro/sounds/message1"),
        None
    );
    assert_eq!(
        astral_core::plugins::packs::sound_file(packs.0, "call_ringing"),
        None
    );
    assert!(packs.select(PACK_SOUNDS, "discord"));
    assert_eq!(
        astral_core::plugins::packs::sound_file(packs.0, "message1"),
        None
    );
}

fn shared_packs(work: &Path) {
    let (bundled, local) = (work.join("packs/bundled"), work.join("packs/local"));
    write(
        &bundled.join("emoji-packs/sample/manifest.toml"),
        "id = 'sample'\nname = 'Bundled'\n",
    );
    write(
        &bundled.join("emoji-packs/sample/origin"),
        "https://example.com/bundled/\n",
    );
    write(
        &local.join("emoji-packs/sample/manifest.toml"),
        "id = 'sample'\nname = 'Local'\n",
    );
    write(
        &local.join("emoji-packs/sample/origin"),
        "https://example.com/sample/\n",
    );
    write(
        &local.join("emoji-packs/sample/signature"),
        "signature = ''\n[files]\n'manifest.toml' = ''\n'emoji/1f600.png' = ''\n'emoji/1F469-200D-1F4BB.png' = ''\n'emoji/2764-fe0f.png' = ''\n'animated/1f600.webp' = ''\n'../secret.png' = ''\n",
    );
    write(
        &bundled.join("icon-packs/sample/manifest.toml"),
        "id = 'sample'\nname = 'Icons'\n[aliases]\nic_alias = 'ic_test'\nic_escape = '../secret'\n",
    );
    write(
        &bundled.join("icon-packs/sample/icons/ic_test@2x.png"),
        "two",
    );
    let handle = settings(&local);
    let packs = Packs::open(handle, &local, &bundled);
    let emoji = packs.list(PACK_EMOJI);
    assert_eq!(emoji.as_array().map(Vec::len), Some(2));
    assert_eq!(emoji[1]["name"], "Local");
    assert!(packs.emoji("1f600").is_empty());
    assert!(!packs.select(PACK_EMOJI, "missing"));
    assert!(packs.select(PACK_EMOJI, "sample") && packs.select(PACK_EMOJI, "sample"));
    assert_eq!(
        packs.emoji("1F600"),
        "https://example.com/sample/animated/1f600.webp"
    );
    support::set_setting(handle, "astral", "emoji-animated", json!(false));
    assert_eq!(
        packs.emoji("1f600"),
        "https://example.com/sample/emoji/1f600.png"
    );
    assert_eq!(
        packs.emoji("1f469-200d-1f4bb"),
        "https://example.com/sample/emoji/1F469-200D-1F4BB.png"
    );
    assert_eq!(
        packs.emoji("2764-fe0f"),
        "https://example.com/sample/emoji/2764-fe0f.png"
    );
    assert!(packs.emoji("1f601").is_empty() && packs.emoji("../../secret").is_empty());
    assert!(packs.select(PACK_ICONS, "sample"));
    assert_eq!(
        packs.icon("ic_test"),
        bundled
            .join("icon-packs/sample/icons/ic_test@2x.png")
            .to_string_lossy()
    );
    assert_eq!(packs.icon("ic_alias"), packs.icon("ic_test"));
    assert!(packs.icon("ic_escape").is_empty());
    assert!(packs.icon("ic_../../secret").is_empty());
    assert!(packs.select(PACK_ICONS, "discord") && packs.icon("ic_test").is_empty());
    assert!(packs.select(PACK_EMOJI, "discord") && packs.emoji("1f600").is_empty());
    write(
        &local.join("font-packs/sans/manifest.toml"),
        "id = 'sans'\nname = 'Sans'\n[faces]\nnormal = 'Sans-Regular.ttf'\nbold = 'System-Bold'\nmedium = '../escape.ttf'\n",
    );
    write(
        &local.join("font-packs/sans/fonts/Sans-Regular.ttf"),
        "font",
    );
    assert!(packs.fonts()["faces"].is_null());
    assert_eq!(packs.list(PACK_FONTS).as_array().map(Vec::len), Some(2));
    assert!(packs.select(PACK_FONTS, "sans"));
    let fonts = packs.fonts();
    assert_eq!(
        fonts["faces"]["normal"]["file"],
        json!(
            local
                .join("font-packs/sans/fonts/Sans-Regular.ttf")
                .to_string_lossy()
        )
    );
    assert_eq!(fonts["faces"]["bold"]["name"], "System-Bold");
    assert!(fonts["faces"]["medium"].is_null());
    assert!(packs.select(PACK_FONTS, "discord") && packs.fonts()["faces"].is_null());
    assert!(astral_core::support::toml_json::parse("invalid = [").is_none());
}

fn theme_parity(work: &Path) {
    let (bundled, local) = (work.join("themes/bundled"), work.join("themes/local"));
    std::fs::create_dir_all(&local).expect("local");
    write(
        &bundled.join("themes/sample.toml"),
        "id = 'sample'\nname = 'Sample'\n[colors]\nFF202020 = 'FF302040'\n[tint]\ncolor = '#8B5CF6'\n[tint.text]\ncolor = '#EEEEFF'\nsaturation = 0.2\n[background]\ngradient = ['#112233', '#445566']\nanimation = 'https://example.com/waves.json'\n",
    );
    write(
        &bundled.join("palettes/discord-raw.toml"),
        "[colors]\nDARK = '#202020'\nLIGHT = '#EEEEEE'\n",
    );
    write(
        &bundled.join("palettes/discord-semantic.toml"),
        "[colors.background]\ndark = ['DARK', 1]\nlight = ['LIGHT', 1]\n\n[colors.BACKGROUND_PRIMARY]\ndark = ['LIGHT', 1]\nlight = ['DARK', 1]\n",
    );
    let handle = settings(&local);

    let themes = Themes {
        settings: handle,
        local: local.to_string_lossy().into_owned(),
        bundled: bundled.to_string_lossy().into_owned(),
    };

    let style = themes.select("sample");
    assert_eq!(colors(&style, "from"), vec![0xFF20_2020, 0xFFEE_EEEE]);
    assert_eq!(colors(&style, "to"), vec![0xFF30_2040, 0xFF30_2040]);
    assert_eq!(style["tint"].as_u64(), Some(0xFF8B_5CF6));
    assert_eq!(
        style["surfaces"][SURFACE_TEXT]["color"].as_u64(),
        Some(0xFFEE_EEFF)
    );
    assert_eq!(colors(&style, "gradient"), vec![0xFF11_2233, 0xFF44_5566]);
    assert_eq!(
        style["animation"].as_str(),
        Some("https://example.com/waves.json")
    );
    assert_eq!(themes.active(), "sample");
    assert!(colors(&themes.select("missing"), "from").is_empty() && themes.active() == "discord");
    assert!(
        themes
            .import(r##"{"name":"My theme","semanticColors":{"background":["#ABCDEF"]}}"##)
            .is_none()
    );
    assert_eq!(themes.active(), "unbound-my-theme");
    assert!(
        themes
            .import(r##"{"name":"My theme","semanticColors":{"background":["#AABBCC"]}}"##)
            .is_none()
    );
    assert_eq!(
        colors(&themes.select(&themes.active()), "to")[0],
        0xFFAA_BBCC
    );
    assert!(
        themes
            .import(r##"{"name":"Pictured","semanticColors":{"background":["#AABBCC"]},"background":{"url":"https://example.com/sky.png","opacity":0.4}}"##)
            .is_none()
    );
    let pictured = themes.select(&themes.active());
    assert_eq!(
        pictured["image"].as_str(),
        Some("https://example.com/sky.png")
    );
    assert_eq!(pictured["imageOpacity"].as_f64(), Some(0.4));
    assert_eq!(pictured["animation"].as_str(), Some(""));
    assert_eq!(style["image"].as_str(), Some(""));
    assert!(
        themes
            .import(r##"{"name":"Tokens","semanticColors":{"BACKGROUND_BASE_LOW":["#112233","#ddeeff"],"TEXT_MUTED":"#445566"}}"##)
            .is_none()
    );
    let tokens = themes.select(&themes.active())["tokens"].clone();

    for expected in [
        json!(["BACKGROUND_BASE_LOW", "dark", "#112233ff"]),
        json!(["BACKGROUND_BASE_LOW", "onyx", "#112233ff"]),
        json!(["BACKGROUND_BASE_LOW", "light", "#ddeeffff"]),
        json!(["TEXT_MUTED", null, "#445566ff"]),
    ] {
        assert!(tokens.as_array().unwrap().contains(&expected), "{tokens}");
    }

    let css = astral_core::plugins::css_theme::as_unbound_theme(
        "/* @name Css Night */\n:root { --tone: #13579b; --background-primary: var(--tone); }",
    );
    assert!(themes.import(&css.to_string()).is_none());
    assert_eq!(themes.active(), "css-css-night");
    assert_eq!(
        colors(&themes.select(&themes.active()), "to")[0],
        0xFF13_579B
    );
    assert!(themes.import("[]").is_some());
    let listed = themes.list();
    let active = themes.active();
    on_page("themes", move |_, _| listed.clone());
    on_page("activeTheme", move |_, _| json!(active));
    configure_pages(handle, "0.0.1");
    let design = astral_core::settings::pages::model("design");
    assert_eq!(design.title, "Design");
    let mut converted = false;
    astral_core::settings::navigator::with_spec(&design, |spec| {
        let title = unsafe { core::ffi::CStr::from_ptr(spec.title) };
        assert_eq!(title.to_str(), Ok("Design"));
        converted = true;
    });
    assert!(converted);
    reset_pages();
}

fn failed_catalog_checks(work: &Path) {
    use astral_core::settings::pages::{catalog_retry_delay, refresh_catalog_if_due};
    use std::sync::atomic::{AtomicBool, Ordering};
    assert_eq!(catalog_retry_delay(1), 60);
    assert_eq!(catalog_retry_delay(3), 240);
    assert_eq!(catalog_retry_delay(u32::MAX), SIX_HOURS);

    let root = work.join("failed-catalog-checks");
    std::fs::create_dir_all(&root).expect("root");
    let handle = settings(&root);
    let offline = std::sync::Arc::new(AtomicBool::new(true));
    let refreshes = support::recorder::<()>();
    let checked = offline.clone();
    on_page("catalogError", move |_, _| {
        json!(if checked.load(Ordering::Acquire) {
            "offline"
        } else {
            ""
        })
    });
    let refreshed = refreshes.clone();
    on_page("refreshCatalog", move |_, reply| {
        refreshed.lock().expect("refreshes").push(());

        if let Some(reply) = reply {
            reply(None);
        }

        Value::Null
    });
    configure_pages(handle, "0.0.1");
    let check = |now: i64, force: bool| refresh_catalog_if_due(now, force, support::changed());

    let last_check = || {
        astral_core::settings::pages::stored_value("catalog-refreshed-at")
            .and_then(|value| value.as_i64())
    };

    assert!(check(10_000, true));
    assert_eq!(last_check(), None);
    assert!(!check(10_059, false));
    assert!(check(10_060, false));
    assert!(!check(10_179, false));
    offline.store(false, Ordering::Release);
    assert!(check(10_180, false));
    assert_eq!(last_check(), Some(10_180));
    assert!(!check(10_300, false));
    assert_eq!(support::recorded(&refreshes).len(), 3);
    reset_pages();
}

fn catalog_updates(work: &Path) {
    use astral_core::settings::pages::{action, catalog_refresh_due, refresh_catalog_if_due};
    assert!(catalog_refresh_due(1000, 0));
    assert!(!catalog_refresh_due(1000 + 60, 1000));
    assert!(catalog_refresh_due(1000 + SIX_HOURS, 1000));
    assert!(catalog_refresh_due(500, 1000));
    let root = work.join("catalog-updates");
    std::fs::create_dir_all(&root).expect("root");
    let handle = settings(&root);
    let (installs, notices, refreshes) = (
        support::recorder::<String>(),
        support::recorder::<String>(),
        support::recorder::<()>(),
    );
    on_page(
        "catalog",
        |_, _| json!({"astral": {"version": "0.0.2", "published": "0.0.2"}, "themes": [{"id": "astral.theme", "name": "Theme", "version": "2.0"}], "emoji-packs": [{"id": "fluent", "name": "Fluent", "version": "0.0.4"}]}),
    );
    on_page(
        "themes",
        |_, _| json!([{"id": "astral.theme", "version": "1.0"}]),
    );
    on_page(
        "emojiPacks",
        |_, _| json!([{"id": "fluent", "version": "0.0.2"}]),
    );
    let installed = installs.clone();
    on_page("installPackage", move |arguments, _| {
        let package = arguments[0]["id"].as_str().unwrap_or_default();
        installed.lock().expect("installs").push(format!(
            "{}:{package}",
            arguments[1].as_str().unwrap_or_default()
        ));
        Value::Null
    });
    let refreshed = refreshes.clone();
    on_page("refreshCatalog", move |_, reply| {
        refreshed.lock().expect("refreshes").push(());

        if let Some(reply) = reply {
            reply(None);
        }

        Value::Null
    });
    let noticed = notices.clone();
    on_page("notify", move |arguments, _| {
        noticed
            .lock()
            .expect("notices")
            .push(arguments[0].as_str().unwrap_or_default().to_owned());
        Value::Null
    });
    configure_pages(handle, "0.0.1");
    let changes = support::recorder::<()>();
    let counted = changes.clone();
    let changed: astral_core::support::host_callback::Changed =
        std::sync::Arc::new(move || counted.lock().expect("changes").push(()));
    refresh_catalog_if_due(10_000, true, changed.clone());
    assert_eq!(
        (
            support::recorded(&refreshes).len(),
            support::recorded(&changes).len()
        ),
        (1, 1)
    );
    assert_eq!(
        support::recorded(&installs),
        vec![
            "theme:astral.theme".to_owned(),
            "emoji-pack:fluent".to_owned()
        ]
    );
    assert_eq!(
        support::recorded(&notices),
        vec!["astral 0.0.2 Is Available".to_owned()]
    );
    refresh_catalog_if_due(10_060, false, changed.clone());
    assert_eq!(support::recorded(&refreshes).len(), 1);
    refresh_catalog_if_due(10_000 + SIX_HOURS, false, changed.clone());
    assert_eq!(
        (
            support::recorded(&refreshes).len(),
            support::recorded(&notices).len()
        ),
        (2, 1)
    );
    action("updates", "switch.auto-update", support::changed());
    assert!(!setting_flag(handle, "astral", "auto-update", true));
    action("updates", "switch.update-notifications", support::changed());
    assert!(!setting_flag(
        handle,
        "astral",
        "update-notifications",
        true
    ));
    let before = support::recorded(&installs).len();
    refresh_catalog_if_due(0, true, changed);
    assert_eq!(support::recorded(&installs).len(), before);
    reset_pages();
}

#[test]
fn packs_themes_and_pages() {
    let work = support::work("plugins");
    shared_packs(&work);
    sound_packs(&work);
    theme_parity(&work);
    catalog_updates(&work);
    failed_catalog_checks(&work);
    revoked_plugins(&work);
}

fn revoked_plugins(work: &Path) {
    use astral_core::settings::pages::refresh_catalog_if_due;
    let root = work.join("revoked-plugins");
    std::fs::create_dir_all(&root).expect("root");
    let handle = settings(&root);
    let (toggles, notices) = (support::recorder::<String>(), support::recorder::<String>());
    on_page(
        "catalog",
        |_, _| json!({"revoked": [{"id": "astral.bad", "versions": ["1.0.0"], "reason": "Deletes drafts"}]}),
    );
    on_page("plugins", |_, _| {
        json!([
            {"id": "astral.bad", "name": "Bad", "version": "1.0.0", "enabled": true},
            {"id": "astral.fixed", "name": "Fixed", "version": "1.0.1", "enabled": true}
        ])
    });
    let toggled = toggles.clone();
    on_page("setEnabled", move |arguments, _| {
        toggled.lock().expect("toggles").push(format!(
            "{}:{}",
            arguments[0].as_str().unwrap_or_default(),
            arguments[1]
        ));
        Value::Null
    });
    let noticed = notices.clone();
    on_page("notify", move |arguments, _| {
        noticed
            .lock()
            .expect("notices")
            .push(arguments[1].as_str().unwrap_or_default().to_owned());
        Value::Null
    });
    on_page("refreshCatalog", |_, reply| {
        if let Some(reply) = reply {
            reply(None);
        }

        Value::Null
    });
    configure_pages(handle, "0.0.1");
    refresh_catalog_if_due(10_000, true, support::changed());
    assert_eq!(
        support::recorded(&toggles),
        vec!["astral.bad:false".to_owned()]
    );
    assert_eq!(
        support::recorded(&notices),
        vec!["Deletes drafts".to_owned()]
    );
    reset_pages();
}

fn digest(contents: &[u8]) -> Vec<u8> {
    hex(&sha256(contents)).into_bytes()
}

#[test]
fn a_folder_signed_in_the_studio_with_a_passkey_verifies() {
    let data = support::repository().join("crates/core/tests/data");
    let key = std::fs::read_to_string(data.join("passkey-signed.pub")).expect("key");
    let folder = data.join("passkey-signed").to_string_lossy().into_owned();

    assert!(verify_directory(
        key.trim().as_bytes(),
        folder.as_bytes(),
        "main.lua",
        digest
    ));
    assert!(!verify_directory(
        b"MCowBQYDK2VwAyEAGb9ECWmEzf6FQbrBZ9w7lshQhqowtrbLDFw4rXAxZuE=",
        folder.as_bytes(),
        "main.lua",
        digest
    ));
}

#[test]
fn signatures_cover_catalog_and_plugins() {
    let repository = support::repository();
    let key = signing::public_key();
    let key = key.as_bytes();
    let catalog = std::fs::read(repository.join("packages/catalog/index.toml")).expect("catalog");
    let signature = signing::sign(&catalog);
    assert!(verify(key, &catalog, signature.as_bytes()));
    assert!(!verify(
        key,
        &[catalog.as_slice(), b"tampered"].concat(),
        signature.as_bytes()
    ));
    assert!(!verify(key, &catalog, b"invalid"));
    let plugin = repository.join("packages/addons/plugins/show-me-your-name");
    let directory = support::work("signed-plugin");

    for entry in walk(&plugin) {
        let target = directory.join(entry.strip_prefix(&plugin).expect("relative"));
        std::fs::create_dir_all(target.parent().expect("parent")).expect("folders");
        std::fs::copy(&entry, &target).expect("copy");
    }

    signing::sign_addon(&directory);
    let folder = directory.to_string_lossy().into_owned();
    assert!(verify_directory(key, folder.as_bytes(), "main.lua", digest));
    write(&directory.join("unsigned.lua"), "return true");
    assert!(!verify_directory(
        key,
        folder.as_bytes(),
        "main.lua",
        digest
    ));
    std::fs::remove_file(directory.join("unsigned.lua")).expect("remove");
    let main = std::fs::read(directory.join("main.lua")).expect("main");
    write(&directory.join("main.lua"), "return true");
    assert!(!verify_directory(
        key,
        folder.as_bytes(),
        "main.lua",
        digest
    ));
    std::fs::write(directory.join("main.lua"), main).expect("restore");
    let forged = std::fs::read_to_string(directory.join("signature")).expect("signature");
    assert!(
        signed_files(
            key,
            format!("{forged}\n[files.bad]\nvalue = 'x'\n").as_bytes()
        )
        .is_none()
    );
    write(&directory.join("signature"), &"x".repeat((128 << 10) + 1));
    assert!(!verify_directory(
        key,
        folder.as_bytes(),
        "main.lua",
        digest
    ));
    std::fs::remove_file(directory.join("signature")).expect("remove");
    let fifo = std::ffi::CString::new(directory.join("signature").to_string_lossy().as_bytes())
        .expect("path");
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    assert!(!verify_directory(
        key,
        folder.as_bytes(),
        "main.lua",
        digest
    ));
}

fn walk(directory: &Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();

    for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
        let path = entry.path();

        if path.is_dir() {
            files.extend(walk(&path));
        } else {
            files.push(path);
        }
    }

    files
}

fn names(string: AstralRustString) -> Vec<String> {
    take(string)
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty())
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect()
}

fn open_trace(root: &str, now: i64) -> Option<(i64, String, String, Vec<String>, bool)> {
    let mut session = AstralPreviousSession {
        started: 0,
        active: AstralRustString::new(Vec::new()),
        last: AstralRustString::new(Vec::new()),
        stage: AstralRustString::new(Vec::new()),
        running: AstralRustString::new(Vec::new()),
        away: 0,
    };

    let found =
        unsafe { astral_trace_open(root.as_ptr().cast(), root.len(), now, &raw mut session) } != 0;
    let opened = (
        session.started,
        text(session.active),
        text(session.last),
        names(session.running),
        session.away != 0,
    );

    found.then_some(opened)
}

#[test]
fn plugin_trace_keeps_the_versions_of_the_last_session() {
    let root = support::work("plugin-trace-versions")
        .to_string_lossy()
        .into_owned();
    assert!(open_trace(&root, 100).is_none());
    assert_eq!(previous_versions(), None);
    note_environment(r#"{"astral":"0.58.0"}"#);
    note_version("astral.two", "1.0.0-beta.1+5");
    note_version("astral.one", "1.0.0");
    note_version("astral.one", "1.0.1");
    note_version("astral.odd", "1.0\n");
    astral_trace_close();

    open_trace(&root, 200);
    let kept = previous_versions().expect("kept");
    assert_eq!(kept.started, 100);
    assert_eq!(kept.environment, r#"{"astral":"0.58.0"}"#);
    assert_eq!(
        kept.plugins,
        ["astral.one@1.0.1", "astral.two@1.0.0-beta.1+5"]
    );
    astral_trace_close();

    let file = format!("{root}/plugin-trace");
    let mut record = std::fs::read(&file).unwrap();
    record[..8].copy_from_slice(b"astrltr3");
    record[16..26].copy_from_slice(b"astral.one");
    record.truncate(4112);
    std::fs::write(&file, record).unwrap();

    let (started, active, ..) = open_trace(&root, 300).expect("an older record");
    assert_eq!((started, active.as_str()), (200, "astral.one"));
    assert_eq!(previous_versions(), None);
    astral_trace_close();
}

#[test]
fn plugin_trace_names_the_plugin_that_was_running() {
    let root = support::work("plugin-trace").to_string_lossy().into_owned();
    assert!(open_trace(&root, 100).is_none());
    let running = b"astral.one\0astral.two\0";
    unsafe { astral_trace_set_running(running.as_ptr().cast(), running.len()) };
    unsafe { astral_trace_enter(b"astral.one".as_ptr().cast(), "astral.one".len()) };
    unsafe { astral_trace_enter(b"astral.two".as_ptr().cast(), "astral.two".len()) };
    astral_trace_leave();
    astral_trace_close();
    let crashed = open_trace(&root, 200).expect("crashed");
    assert_eq!(
        crashed,
        (
            100,
            "astral.one".to_owned(),
            "astral.two".to_owned(),
            vec!["astral.one".to_owned(), "astral.two".to_owned()],
            false
        )
    );
    unsafe { astral_trace_enter(b"astral.one".as_ptr().cast(), "astral.one".len()) };
    astral_trace_leave();
    set_away(true);
    astral_trace_close();
    let clean = open_trace(&root, 300).expect("clean");
    assert_eq!(
        clean,
        (
            200,
            String::new(),
            "astral.one".to_owned(),
            Vec::new(),
            true
        )
    );
    astral_trace_close();
}
