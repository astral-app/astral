use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use super::file_offer::{self, Offer};
use super::host::{self, Reply, Request};
use super::reports;
use super::state::app;
use crate::lua::host::capture::Captured;
use crate::support::base64::encode_base64;
use crate::support::crypto::hex;
use crate::support::files;
use crate::support::translations::tr;

const LABEL: &str = "Discord";
const OPENS: &str = "discord://";
const OWN_SCHEME: &str = "astral";
const OPENS_THIS_APP: &str = "astral://";
const PROFILE_FILE: &str = "discord-icon.mobileconfig";
const PICTURE_SIDE: i64 = 1024;
const ICON_SIDE: u32 = 432;
const CLIP_SIDE: u32 = 180;
const CANCELLED: &str = "cancelled";
const PATIENCE: Duration = Duration::from_secs(120);
const UUID_BYTES: usize = 16;

static PENDING: AtomicU64 = AtomicU64::new(0);

pub fn choose() -> bool {
    let request = crate::lua::host::next_request();
    PENDING.store(request, Ordering::Relaxed);

    host::request(Request::PickPhoto {
        request,
        max_side: PICTURE_SIDE,
    })
    .flag()
}

pub fn finish(request: u64, picture: Result<&[u8], &str>) -> bool {
    if request == 0
        || PENDING
            .compare_exchange(request, 0, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
    {
        return false;
    }

    let added = match picture {
        Ok(picture) => add(picture),
        Err(reason) => reason == CANCELLED,
    };

    if !added {
        host::toast(tr("ASTRAL_HOME_ICON_FAILED"), "");
    }

    true
}

pub fn finish_capture(request: u64, outcome: &Result<Captured, &str>) -> bool {
    finish(
        request,
        outcome
            .as_ref()
            .map(|captured| captured.data)
            .map_err(|reason| *reason),
    )
}

#[cfg(not(feature = "graphics"))]
pub fn square(_picture: &[u8], _side: u32) -> Option<Vec<u8>> {
    None
}

#[cfg(feature = "graphics")]
pub fn square(picture: &[u8], side: u32) -> Option<Vec<u8>> {
    use image::imageops::{self, FilterType};
    use image::{ImageFormat, RgbaImage};

    let decoded = crate::render::convert::to_rgba(picture, PICTURE_SIDE as u32)?;
    let shorter = decoded.width.min(decoded.height);
    let (left, top) = (
        (decoded.width - shorter) / 2,
        (decoded.height - shorter) / 2,
    );
    let pixels = RgbaImage::from_raw(decoded.width, decoded.height, decoded.data)?;
    let cropped = imageops::crop_imm(&pixels, left, top, shorter, shorter).to_image();
    let mut png = Vec::new();
    imageops::resize(&cropped, side, side, FilterType::CatmullRom)
        .write_to(&mut std::io::Cursor::new(&mut png), ImageFormat::Png)
        .ok()?;

    Some(png)
}

fn add(picture: &[u8]) -> bool {
    let Some(icon) = square(picture, ICON_SIDE) else {
        return false;
    };

    match host::request(Request::PinShortcut {
        title: LABEL,
        url: OPENS,
        icon: &icon,
    }) {
        Reply::Unsupported => square(picture, CLIP_SIDE).is_some_and(|icon| offer(&icon)),
        reply => reply.flag(),
    }
}

fn uuid(bytes: [u8; UUID_BYTES]) -> String {
    let digits = hex(&bytes).to_uppercase();

    [
        &digits[..8],
        &digits[8..12],
        &digits[12..16],
        &digits[16..20],
        &digits[20..],
    ]
    .join("-")
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub struct Clip<'a> {
    pub icon: &'a [u8],
    pub opens: &'a str,
    pub bundle: &'a str,
    pub description: &'a str,
    pub ids: [[u8; UUID_BYTES]; 2],
}

pub fn link_to_this_app(facts: &serde_json::Value) -> &'static str {
    let own = facts["urlSchemes"]
        .as_array()
        .is_some_and(|schemes| schemes.iter().any(|scheme| scheme == OWN_SCHEME));

    if own { OPENS_THIS_APP } else { OPENS }
}

pub fn profile(clip: &Clip) -> String {
    let [clip_id, profile_id] = clip.ids.map(uuid);

    let target = if clip.bundle.is_empty() {
        String::new()
    } else {
        format!(
            "<key>TargetApplicationBundleIdentifier</key><string>{}</string>",
            escaped(clip.bundle)
        )
    };

    let icon = encode_base64(clip.icon);
    let opens = escaped(clip.opens);
    let description = escaped(clip.description);

    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>PayloadType</key><string>Configuration</string>
<key>PayloadVersion</key><integer>1</integer>
<key>PayloadIdentifier</key><string>app.astral.icon.profile.{profile_id}</string>
<key>PayloadUUID</key><string>{profile_id}</string>
<key>PayloadDisplayName</key><string>{LABEL} (astral)</string>
<key>PayloadDescription</key><string>{description}</string>
<key>PayloadRemovalDisallowed</key><false/>
<key>PayloadContent</key><array><dict>
<key>PayloadType</key><string>com.apple.webClip.managed</string>
<key>PayloadVersion</key><integer>1</integer>
<key>PayloadIdentifier</key><string>app.astral.icon.{clip_id}</string>
<key>PayloadUUID</key><string>{clip_id}</string>
<key>PayloadDisplayName</key><string>{LABEL}</string>
<key>Label</key><string>{LABEL}</string>
<key>URL</key><string>{opens}</string>
<key>Icon</key><data>{icon}</data>
<key>IsRemovable</key><true/>
<key>FullScreen</key><true/>
<key>Precomposed</key><true/>
<key>IgnoreManifestScope</key><true/>
{target}
</dict></array>
</dict></plist>
"#
    )
}

fn write_profile(folder: &Path, icon: &[u8]) -> std::io::Result<Offer> {
    let profile = profile(&Clip {
        icon,
        opens: link_to_this_app(&reports::environment_facts()),
        bundle: &reports::bundle_identifier(),
        description: tr("ASTRAL_HOME_ICON_PROFILE"),
        ids: [file_offer::random()?, file_offer::random()?],
    });
    let file = folder.join(PROFILE_FILE);

    if !files::write_atomically(&file, profile.as_bytes()) {
        return Err(std::io::ErrorKind::WriteZero.into());
    }

    Offer::new(&file)
}

fn safari_first(address: &str) -> [String; 2] {
    [format!("x-safari-{address}"), address.to_owned()]
}

fn offer(icon: &[u8]) -> bool {
    let Some(current) = app() else {
        return false;
    };

    let folder = Path::new(&current.state);

    let Ok((offer, address)) = write_profile(folder, icon)
        .and_then(|offer| offer.address().map(|address| (offer, address)))
    else {
        return false;
    };

    let work = crate::lua::host::next_request();
    host::request(Request::ContinueWork {
        request: work,
        title: tr("ASTRAL_HOME_ICON_PROFILE"),
    });
    host::request(Request::OpenFirstUrl {
        urls: &safari_first(&address),
    });
    let file = folder.join(PROFILE_FILE);
    std::thread::spawn(move || {
        let taken = offer.wait_for_pickup(PATIENCE);
        host::request(Request::EndWork {
            request: work,
            success: taken,
        });
        files::remove(&file);
    });

    true
}
