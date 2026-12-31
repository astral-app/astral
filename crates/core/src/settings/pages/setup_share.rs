use std::sync::Arc;

use serde_json::{Value, json};

use super::{catalog_package, flag, host_list, plugins, string};
use crate::app::theme_card;
use crate::plugins::bundles::is_part;
use crate::support::translations::{tr, tr_with};

pub const LINK_PREFIX: &str = "astral://setup?addons=";
pub const COMPACT_PREFIX: &str = "astral://setup?set=";
pub const PLAIN_ADDONS: usize = 64;
pub const MAXIMUM_ADDONS: usize = 512;
const OFFICIAL_PREFIX: &str = "astral.";
const GROUP_END: char = '~';
const BUNDLE: &str = "bundle";
const BUNDLES_FRAGMENT: &str = "bundles=";
const SHARE_SHEET: u64 = crate::app::star_prompt::SHEET - 3;

#[cfg(feature = "graphics")]
const QR_MODULE_PIXELS: u32 = 8;

pub(super) const QR_SIZE: f64 = 240.0;
const CARD_WIDTH: f64 = 200.0;

const KINDS: [&str; 7] = [
    "plugin",
    "theme",
    "icon-pack",
    "emoji-pack",
    "font-pack",
    "sound-pack",
    "shader",
];

const COMPACT_KINDS: [(&str, &str); 7] = [
    ("p", "plugin"),
    ("t", "theme"),
    ("i", "icon-pack"),
    ("e", "emoji-pack"),
    ("f", "font-pack"),
    ("s", "sound-pack"),
    ("h", "shader"),
];

pub(super) const LISTED_KINDS: [(&str, &str); 7] = [
    ("theme", "themes"),
    ("icon-pack", "iconPacks"),
    ("emoji-pack", "emojiPacks"),
    ("font-pack", "fontPacks"),
    ("sound-pack", "soundPacks"),
    ("shader", "shaders"),
    (BUNDLE, "bundles"),
];

pub fn valid_identifier(identifier: &str) -> bool {
    !identifier.is_empty()
        && identifier.len() <= 128
        && identifier
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

fn shortened(identifier: &str) -> String {
    match identifier.strip_prefix(OFFICIAL_PREFIX) {
        Some(rest) => format!(".{rest}"),
        None => identifier.to_owned(),
    }
}

fn lengthened(identifier: &str) -> String {
    match identifier.strip_prefix('.') {
        Some(rest) => format!("{OFFICIAL_PREFIX}{rest}"),
        None => identifier.to_owned(),
    }
}

fn compact_link(addons: &[(String, String)]) -> String {
    let groups: Vec<String> = COMPACT_KINDS
        .iter()
        .filter_map(|(letter, kind)| {
            let listed: Vec<String> = addons
                .iter()
                .filter(|(owned, _)| owned == kind)
                .map(|(_, identifier)| shortened(identifier))
                .collect();

            (!listed.is_empty()).then(|| format!("{letter}:{}", listed.join(",")))
        })
        .collect();

    format!("{COMPACT_PREFIX}{}", groups.join(&GROUP_END.to_string()))
}

fn compact_entries(listed: &str) -> Option<Vec<(&'static str, String)>> {
    let mut entries = Vec::new();

    for group in listed.split(GROUP_END).filter(|group| !group.is_empty()) {
        let (letter, identifiers) = group.split_once(':')?;
        let (_, kind) = COMPACT_KINDS.iter().find(|(known, _)| *known == letter)?;
        entries.extend(
            identifiers
                .split(',')
                .filter(|identifier| !identifier.is_empty())
                .map(|identifier| (*kind, lengthened(identifier))),
        );
    }

    Some(entries)
}

fn plain_entries(listed: &str) -> Option<Vec<(&'static str, String)>> {
    listed
        .split(',')
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            let (kind, identifier) = entry.split_once(':')?;
            let kind = KINDS.iter().find(|known| **known == kind)?;

            Some((*kind, identifier.to_owned()))
        })
        .collect()
}

/// Links a setup. Bundles go behind the #, which older versions leave out, since they refuse a kind they don't know.
pub fn link(addons: &[(String, String)]) -> String {
    let (bundles, others): (Vec<_>, Vec<_>) =
        addons.iter().cloned().partition(|(kind, _)| kind == BUNDLE);
    let listed: Vec<String> = bundles
        .into_iter()
        .map(|(_, identifier)| identifier)
        .collect();

    if listed.is_empty() {
        return link_known(&others);
    }

    format!(
        "{}#{BUNDLES_FRAGMENT}{}",
        link_known(&others),
        listed.join(",")
    )
}

/// Links the kinds every version knows. A long setup takes the compact form, since older versions refuse more
/// than 64 addons.
fn link_known(addons: &[(String, String)]) -> String {
    if addons.len() > PLAIN_ADDONS {
        return compact_link(addons);
    }

    let listed: Vec<String> = addons
        .iter()
        .map(|(kind, identifier)| format!("{kind}:{identifier}"))
        .collect();

    format!("{LINK_PREFIX}{}", listed.join(","))
}

pub fn parse(url: &str) -> Option<Vec<(String, String)>> {
    let (url, fragment) = url.split_once('#').unwrap_or((url, ""));
    let bundles = fragment
        .strip_prefix(BUNDLES_FRAGMENT)
        .unwrap_or_default()
        .split(',')
        .filter(|identifier| !identifier.is_empty())
        .map(|identifier| (BUNDLE, identifier.to_owned()));

    let known = match url.strip_prefix(COMPACT_PREFIX) {
        Some(listed) => compact_entries(listed)?,
        None => plain_entries(url.strip_prefix(LINK_PREFIX)?)?,
    };

    let mut addons: Vec<(String, String)> = Vec::new();

    for (kind, identifier) in known.into_iter().chain(bundles) {
        if !valid_identifier(&identifier) {
            return None;
        }

        let addon = (kind.to_owned(), identifier);

        if !addons.contains(&addon) {
            addons.push(addon);
        }
    }

    (!addons.is_empty() && addons.len() <= MAXIMUM_ADDONS).then_some(addons)
}

fn shared_addons() -> Vec<(String, String)> {
    let mut addons: Vec<(String, String)> = plugins()
        .iter()
        .filter(|plugin| !flag(plugin, "internal") && flag(plugin, "enabled"))
        .map(|plugin| ("plugin".to_owned(), string(plugin, "id")))
        .collect();

    for (kind, listed) in LISTED_KINDS {
        addons.extend(
            host_list(listed)
                .iter()
                .filter(|entry| !is_part(entry))
                .map(|entry| (kind.to_owned(), string(entry, "id"))),
        );
    }

    addons.retain(|(kind, identifier)| {
        valid_identifier(identifier) && catalog_package(kind, identifier).is_some()
    });
    addons
}

#[cfg(feature = "graphics")]
pub fn qr_png(text: &str) -> Option<Vec<u8>> {
    let code = qrcode::QrCode::with_error_correction_level(text, qrcode::EcLevel::L).ok()?;
    let width = code.width() as u32;
    let quiet = 4;
    let side = (width + quiet * 2) * QR_MODULE_PIXELS;
    let colors = code.to_colors();
    let image = image::GrayImage::from_fn(side, side, |x, y| {
        let column = (x / QR_MODULE_PIXELS).checked_sub(quiet);
        let line = (y / QR_MODULE_PIXELS).checked_sub(quiet);
        let dark = column
            .zip(line)
            .filter(|(column, line)| *column < width && *line < width)
            .is_some_and(|(column, line)| {
                colors[(line * width + column) as usize] == qrcode::Color::Dark
            });

        image::Luma([if dark { 0 } else { 255 }])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).ok()?;

    Some(bytes.into_inner())
}

#[cfg(not(feature = "graphics"))]
pub(super) fn qr_image(_: &str) -> Option<String> {
    None
}

#[cfg(feature = "graphics")]
pub(super) fn qr_image(text: &str) -> Option<String> {
    let name = crate::support::generated_images::register(qr_png(text)?);

    Some(format!("res://{name}"))
}

fn sheet_spec(title: &str, link: &str, texts: Vec<Value>) -> Value {
    let mut items = Vec::new();

    if let Some(image) = qr_image(link) {
        items.push(json!({"type": "row", "justify": "center", "items": [
            {"type": "image", "url": image, "width": QR_SIZE, "height": QR_SIZE},
        ]}));
    }

    items.extend(texts);
    items.push(json!({"type": "buttons", "buttons": [
        {"label": tr("ASTRAL_SETUP_SHARE_LINK"), "action": "share", "style": "primary"},
    ]}));

    json!({"title": title, "compact": true, "items": items})
}

fn share_spec(link: &str, count: usize, left_out: usize) -> Value {
    let mut texts = vec![
        json!({"type": "text", "text": tr_with("ASTRAL_SETUP_SHARE_COUNT", &[("count", count.to_string())])}),
    ];

    if left_out > 0 {
        texts.push(json!({"type": "text", "color": "danger", "text": tr_with("ASTRAL_SETUP_SHARE_LEFT_OUT", &[("count", left_out.to_string())])}));
    }

    sheet_spec(tr("ASTRAL_SETUP_SHARE"), link, texts)
}

fn share_text(text: &str) {
    crate::lua::host::platform_flag(crate::lua::host::platform_call::Call::ShareText { text });
}

fn open_sheet(spec: &Value, link: String) {
    let events: crate::app::phoenix_sheets::EventHandler =
        Arc::new(move |action: &str, _: &str, ended: bool| {
            if !ended && action == "share" {
                share_text(&link);
            }
        });
    crate::app::phoenix_sheets::open(SHARE_SHEET, spec, events);
}

fn theme_picture_uri(theme: &Value) -> Option<String> {
    let picture = theme_card::picture(theme)?;

    Some(format!(
        "res://{}",
        crate::support::generated_images::register(picture)
    ))
}

fn theme_spec(theme: &Value, link: Option<&str>) -> Value {
    let name = string(theme, "name");
    let mut items = Vec::new();
    let mut buttons = Vec::new();

    if let Some(image) = theme_picture_uri(theme) {
        items.push(json!({"type": "row", "justify": "center", "items": [
            {"type": "image", "url": image, "width": CARD_WIDTH, "height": CARD_WIDTH * theme_card::HEIGHT / theme_card::WIDTH},
        ]}));
        items.push(json!({"type": "text", "text": tr_with("ASTRAL_THEME_SHARE_PICTURE_NOTE", &[("name", name.clone())])}));
        buttons.push(json!({"label": tr("ASTRAL_THEME_SHARE_PICTURE"), "action": "picture", "style": "primary"}));
    }

    if link.is_some() {
        items.push(
            json!({"type": "text", "text": tr_with("ASTRAL_THEME_SHARE_NOTE", &[("name", name)])}),
        );
        buttons.push(json!({"label": tr("ASTRAL_SETUP_SHARE_LINK"), "action": "share"}));
    }

    items.push(json!({"type": "buttons", "buttons": buttons}));

    json!({"title": tr("ASTRAL_THEME_SHARE"), "compact": true, "items": items})
}

pub fn share_theme(theme: &Value) {
    let link = crate::app::own_themes::link(theme);
    let spec = theme_spec(theme, link.as_deref());
    let theme = theme.clone();
    let events: crate::app::phoenix_sheets::EventHandler =
        Arc::new(move |action: &str, _: &str, ended: bool| match action {
            _ if ended => {}
            "picture" => theme_card::send(&theme),
            "share" => share_text(link.as_deref().unwrap_or_default()),
            _ => {}
        });
    crate::app::phoenix_sheets::open(SHARE_SHEET, &spec, events);
}

pub fn share() {
    let mut addons = shared_addons();

    if addons.is_empty() {
        crate::app::host::toast(tr("ASTRAL_SETUP_SHARE_EMPTY"), "");
        return;
    }

    let left_out = addons.len().saturating_sub(MAXIMUM_ADDONS);
    addons.truncate(MAXIMUM_ADDONS);
    let link = link(&addons);
    let spec = share_spec(&link, addons.len(), left_out);
    open_sheet(&spec, link);
}

#[cfg(test)]
mod tests {
    use super::{
        COMPACT_PREFIX, LINK_PREFIX, MAXIMUM_ADDONS, PLAIN_ADDONS, link, parse, share_spec,
    };

    fn addon(kind: &str, identifier: &str) -> (String, String) {
        (kind.to_owned(), identifier.to_owned())
    }

    #[test]
    fn links_round_trip_and_drop_duplicates() {
        let addons = [
            addon("plugin", "astral.declutter"),
            addon("theme", "midnight"),
        ];
        let shared = link(&addons);

        assert_eq!(
            shared,
            format!("{LINK_PREFIX}plugin:astral.declutter,theme:midnight")
        );
        assert_eq!(parse(&shared).as_deref(), Some(addons.as_slice()));
        assert_eq!(
            parse(&format!("{LINK_PREFIX}theme:midnight,theme:midnight")).map(|found| found.len()),
            Some(1)
        );
    }

    #[test]
    fn older_versions_read_a_setup_without_its_bundles() {
        let theme = addon("theme", "midnight");
        let campfire = addon("bundle", "campfire");
        let shared = link(&[campfire.clone(), theme.clone()]);

        assert_eq!(
            shared,
            format!("{LINK_PREFIX}theme:midnight#bundles=campfire")
        );
        assert_eq!(parse(&shared), Some(vec![theme.clone(), campfire.clone()]));
        assert_eq!(
            parse(shared.split('#').next().expect("link")),
            Some(vec![theme])
        );
        assert_eq!(
            parse(&link(std::slice::from_ref(&campfire))),
            Some(vec![campfire])
        );
        assert_eq!(parse(&format!("{LINK_PREFIX}#bundles=../x")), None);
    }

    #[test]
    fn rejects_unknown_kinds_odd_identifiers_and_oversized_lists() {
        assert_eq!(parse(&format!("{LINK_PREFIX}script:x")), None);
        assert_eq!(parse(&format!("{LINK_PREFIX}plugin:../x")), None);
        assert_eq!(parse(LINK_PREFIX), None);
        assert_eq!(parse("astral://setup?other=plugin:x"), None);

        let many: Vec<String> = (0..=MAXIMUM_ADDONS)
            .map(|index| format!("plugin:p{index}"))
            .collect();
        assert_eq!(parse(&format!("{LINK_PREFIX}{}", many.join(","))), None);
    }

    #[test]
    fn a_long_setup_keeps_every_addon_in_a_shorter_link() {
        let mut addons: Vec<_> = (0..=PLAIN_ADDONS)
            .map(|index| addon("plugin", &format!("astral.plugin-{index}")))
            .collect();
        addons.push(addon("theme", "midnight"));
        addons.push(addon("sound-pack", "example.sounds"));
        let shared = link(&addons);

        assert!(shared.starts_with(&format!("{COMPACT_PREFIX}p:.plugin-0,.plugin-1,")));
        assert!(shared.ends_with("~t:midnight~s:example.sounds"));
        assert_eq!(parse(&shared), Some(addons));
        assert_eq!(parse(&format!("{COMPACT_PREFIX}x:one")), None);
        assert_eq!(parse(&format!("{COMPACT_PREFIX}p:../x")), None);
        assert!(link(&[addon("theme", "midnight")]).starts_with(LINK_PREFIX));
    }

    #[test]
    fn the_share_sheet_says_how_many_addons_were_left_out() {
        let texts = |left_out| {
            share_spec("astral://setup", 1, left_out)["items"]
                .as_array()
                .expect("items")
                .iter()
                .filter(|item| item["type"] == "text")
                .count()
        };

        assert_eq!(texts(3), texts(0) + 1);
    }

    #[cfg(feature = "graphics")]
    #[test]
    fn draws_a_square_qr_png() {
        let png = super::qr_png(&format!("{LINK_PREFIX}plugin:astral.declutter")).expect("png");
        let image = image::load_from_memory(&png).expect("decodes");

        assert_eq!(image.width(), image.height());
        assert!(image.width() >= 200);
    }
}
