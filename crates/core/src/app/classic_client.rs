use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::json;

use crate::lua::host::platform_call::Call;
use crate::support::translations::tr;

pub const PROMPT: u64 = super::recovery::PROMPT - 7;
const RELEASES: &str = "https://github.com/astral-app/astral/releases/latest";
const SETTLE: Duration = Duration::from_millis(1500);

static TOLD: AtomicBool = AtomicBool::new(false);

pub fn refused() {
    if TOLD.swap(true, Ordering::AcqRel) {
        return;
    }

    crate::support::executor::after(SETTLE, || {
        let spec = json!({
            "title": tr("ASTRAL_CLASSIC_CLIENT_TITLE"),
            "message": tr("ASTRAL_CLASSIC_CLIENT_MESSAGE"),
            "image": "",
            "confirm": tr("ASTRAL_CLASSIC_CLIENT_RELEASES"),
            "cancel": tr("ASTRAL_CLASSIC_CLIENT_CLOSE"),
            "destructive": false,
        })
        .to_string();
        super::confirm(PROMPT, &spec);
    });
}

pub fn answered(open_releases: bool) {
    if open_releases {
        crate::lua::host::platform_flag(Call::OpenUrl { url: RELEASES });
    }
}
