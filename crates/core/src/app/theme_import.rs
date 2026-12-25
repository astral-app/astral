use std::sync::atomic::{AtomicU64, Ordering};

use super::host::{self, Request};
use super::state::app;
use super::theme;
use crate::plugins::css_theme;
use crate::support::translations::tr;

pub const IMPORTED_THEME: &str = "Imported";
const THEME_EXTENSIONS: &str = "json\ncss\npng\njpg\nwebp";

static PENDING: AtomicU64 = AtomicU64::new(0);

pub fn begin() {
    let request = crate::lua::host::NEXT_REQUEST.fetch_add(1, Ordering::Relaxed);
    PENDING.store(request, Ordering::Relaxed);
    host::request(Request::PickFile {
        request,
        extensions: THEME_EXTENSIONS,
    });
}

pub fn finish(request: u64, data: Option<&[u8]>, error: Option<&str>) -> bool {
    if request == 0
        || PENDING
            .compare_exchange(request, 0, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
    {
        return false;
    }

    match (data, error) {
        (Some(data), _) if super::theme_card::is_picture(data) => super::theme_card::offer(data),
        (Some(data), _) => import(&String::from_utf8_lossy(data)),
        (None, Some(error)) => host::toast(tr("ASTRAL_THEME_IMPORT_FAILED"), error),
        (None, None) => {}
    }

    true
}

pub fn unbound_source(source: &str) -> Result<String, String> {
    if !css_theme::is_css(source) {
        return Ok(source.to_owned());
    }

    if css_theme::colours(source).is_empty() && css_theme::remote_imports(source) > 0 {
        return Err(tr("ASTRAL_THEME_IMPORT_REMOTE_CSS").to_owned());
    }

    Ok(css_theme::as_unbound_theme(source).to_string())
}

fn import(source: &str) {
    let Some(current) = app() else { return };

    let source = match unbound_source(source) {
        Ok(source) => source,
        Err(error) => {
            host::toast(tr("ASTRAL_THEME_IMPORT_FAILED"), &error);
            return;
        }
    };

    if let Some(error) = theme::import_unbound(current, &source, IMPORTED_THEME) {
        host::toast(tr("ASTRAL_THEME_IMPORT_FAILED"), &error);
        return;
    }

    theme::apply(current, &theme::active(current));
    super::refresh_settings();
    host::toast(tr("ASTRAL_THEME_IMPORTED"), "");
}
