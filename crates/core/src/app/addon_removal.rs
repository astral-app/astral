use std::path::Path;

use astral_sync_format::{BUNDLES, is_own_theme};
use serde_json::Value;

use super::state::{App, DEFAULT_PACK, PackKind};
use super::{own_themes, select_pack, show_pack, theme, theme_schedule};
use crate::plugins::bundles::{is_part, text};
use crate::plugins::signers;

const THEMES: &str = "themes";

fn pack_kind(folder: &str) -> Option<PackKind> {
    [
        PackKind::Icons,
        PackKind::Emoji,
        PackKind::Fonts,
        PackKind::Sounds,
    ]
    .into_iter()
    .find(|kind| folder.strip_suffix('s') == Some(kind.setting()))
}

fn delete_theme(current: &App, identifier: &str) -> bool {
    let file = Path::new(&current.state)
        .join(THEMES)
        .join(format!("{identifier}.toml"));

    if std::fs::remove_file(file).is_err() {
        return false;
    }

    let left = own_themes::listed(current, identifier).is_some();

    if !left {
        theme_schedule::forget(current, identifier);
    }

    if theme::active(current) == identifier {
        theme::apply(current, if left { identifier } else { DEFAULT_PACK });
    }

    true
}

fn delete_pack(current: &App, folder: &str, kind: PackKind, identifier: &str) -> bool {
    let directory = Path::new(&current.state).join(folder).join(identifier);

    if std::fs::remove_dir_all(directory).is_err() {
        return false;
    }

    current.invalidate_packs();

    if current.active_pack(kind) != identifier {
        return true;
    }

    let left = current
        .packs(kind)
        .as_array()
        .is_some_and(|packs| packs.iter().any(|pack| text(pack, "id") == identifier));

    if left {
        show_pack(current, kind);
    } else {
        select_pack(current, kind, DEFAULT_PACK);
    }

    true
}

/// Whether the user can uninstall a theme or pack: it came from the marketplace and not with astral or a bundle.
pub fn removable(entry: &Value) -> bool {
    entry["bundled"].as_bool() != Some(true) && !is_part(entry)
}

/// Removes a theme, pack or bundle, and puts Discord's own look back where it was in use.
pub fn uninstall(current: &App, folder: &str, identifier: &str) -> bool {
    if !crate::plugins::marketplace::valid_package_identifier(identifier) {
        return false;
    }

    if folder == THEMES && is_own_theme(identifier) {
        return own_themes::delete(current, identifier);
    }

    if folder == BUNDLES {
        return super::bundles::uninstall(current, identifier);
    }

    let removed = match pack_kind(folder) {
        Some(kind) => delete_pack(current, folder, kind, identifier),
        None => folder == THEMES && delete_theme(current, identifier),
    };

    if removed {
        signers::uninstalled(&signers::addon_name(folder, identifier));
        super::cloud::addon_uninstalled(folder, identifier);
        super::cloud::local_changed();
        crate::lua::host::emit_event("addons.change");
        super::refresh_settings();
    }

    removed
}
