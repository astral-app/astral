use std::sync::Arc;

use serde_json::{Value, json};

use super::{catalog_package, flag, host_list, plugins, string};
use crate::support::translations::{tr, tr_with};

pub const LINK_PREFIX: &str = "astral://setup?addons=";
pub const MAXIMUM_ADDONS: usize = 64;
const SHARE_SHEET: u64 = crate::app::star_prompt::SHEET - 3;
#[cfg(feature = "graphics")]
const QR_MODULE_PIXELS: u32 = 8;
const QR_SIZE: f64 = 240.0;
const KINDS: [&str; 6] = [
    "plugin",
    "theme",
    "icon-pack",
    "emoji-pack",
    "font-pack",
    "sound-pack",
];
const LISTED_KINDS: [(&str, &str); 5] = [
    ("theme", "themes"),
    ("icon-pack", "iconPacks"),
    ("emoji-pack", "emojiPacks"),
    ("font-pack", "fontPacks"),
    ("sound-pack", "soundPacks"),
];

pub fn valid_identifier(identifier: &str) -> bool {
    !identifier.is_empty()
        && identifier.len() <= 128
        && identifier
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

pub fn link(addons: &[(String, String)]) -> String {
    let listed: Vec<String> = addons
        .iter()
        .take(MAXIMUM_ADDONS)
        .map(|(kind, identifier)| format!("{kind}:{identifier}"))
        .collect();

    format!("{LINK_PREFIX}{}", listed.join(","))
}

pub fn parse(url: &str) -> Option<Vec<(String, String)>> {
    let listed = url.strip_prefix(LINK_PREFIX)?.split('#').next()?;
    let mut addons: Vec<(String, String)> = Vec::new();

    for entry in listed.split(',').filter(|entry| !entry.is_empty()) {
        let (kind, identifier) = entry.split_once(':')?;

        if !KINDS.contains(&kind) || !valid_identifier(identifier) {
            return None;
        }

        let addon = (kind.to_owned(), identifier.to_owned());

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
                .map(|entry| (kind.to_owned(), string(entry, "id"))),
        );
    }

    addons.retain(|(kind, identifier)| {
        valid_identifier(identifier) && catalog_package(kind, identifier).is_some()
    });
    addons.truncate(MAXIMUM_ADDONS);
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
fn qr_image(_: &str) -> Option<String> {
    None
}

#[cfg(feature = "graphics")]
fn qr_image(text: &str) -> Option<String> {
    let name = crate::support::generated_images::register(qr_png(text)?);

    Some(format!("res://{name}"))
}

fn share_spec(link: &str, count: usize) -> Value {
    let mut items = Vec::new();

    if let Some(image) = qr_image(link) {
        items.push(json!({"type": "row", "justify": "center", "items": [
            {"type": "image", "url": image, "width": QR_SIZE, "height": QR_SIZE},
        ]}));
    }

    items.push(json!({"type": "text", "text": tr_with("ASTRAL_SETUP_SHARE_COUNT", &[("count", count.to_string())])}));
    items.push(json!({"type": "buttons", "buttons": [
        {"label": tr("ASTRAL_SETUP_SHARE_LINK"), "action": "share", "style": "primary"},
    ]}));

    json!({"title": tr("ASTRAL_SETUP_SHARE"), "compact": true, "items": items})
}

pub fn share() {
    let addons = shared_addons();

    if addons.is_empty() {
        crate::app::host::toast(tr("ASTRAL_SETUP_SHARE_EMPTY"), "");
        return;
    }

    let link = link(&addons);
    let spec = share_spec(&link, addons.len());
    let events: crate::app::phoenix_sheets::EventHandler =
        Arc::new(move |action: &str, _: &str, ended: bool| {
            if !ended && action == "share" {
                crate::lua::host::platform_flag(crate::lua::host::platform_call::Call::ShareText {
                    text: &link,
                });
            }
        });
    crate::app::phoenix_sheets::open(SHARE_SHEET, &spec, events);
}

#[cfg(test)]
mod tests {
    use super::{LINK_PREFIX, MAXIMUM_ADDONS, link, parse};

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

    #[cfg(feature = "graphics")]
    #[test]
    fn draws_a_square_qr_png() {
        let png = super::qr_png(&format!("{LINK_PREFIX}plugin:astral.declutter")).expect("png");
        let image = image::load_from_memory(&png).expect("decodes");

        assert_eq!(image.width(), image.height());
        assert!(image.width() >= 200);
    }
}
