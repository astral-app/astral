use crate::support::question::Question;

use super::model::{Page, Row};
use super::pages::{ROW_DANGER, ROW_INFO, ROW_LINK, local_time, mana_asset, page, row, section};
use crate::app::cloud::sessions::{self, Session, Sessions};
use crate::app::cloud::{self, Pending};
use crate::support::translations::{tr, tr_with};

pub const ROUTE: &str = "sync-devices";
const SIGN_OUT: &str = "device-sign-out.";
const SIGN_OUT_OTHERS: &str = "device-sign-out-others";

#[optimize(size)]
pub fn open_row() -> Row {
    row(
        ROUTE,
        tr("ASTRAL_CLOUD_DEVICES"),
        "res://ic_mana_laptop_phone",
        ROW_LINK,
    )
}

#[optimize(size)]
fn session_row(session: &Session) -> Row {
    let name = session
        .device
        .clone()
        .or_else(|| session.current.then(crate::app::reports::device_name))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| tr("ASTRAL_CLOUD_DEVICE_UNKNOWN").to_owned());
    let shown = row(
        &format!("device.{}", session.id),
        &name,
        "res://ic_mana_mobile_phone",
        ROW_INFO,
    );

    if session.current {
        return shown.subtitle(tr("ASTRAL_CLOUD_DEVICE_CURRENT"));
    }

    shown
        .subtitle(tr_with(
            "ASTRAL_CLOUD_DEVICE_LAST_USED",
            &[("date", local_time(session.used_at / 1000))],
        ))
        .button(
            format!("{SIGN_OUT}{}", session.id),
            tr("ASTRAL_CLOUD_SIGN_OUT"),
            true,
        )
}

#[optimize(size)]
pub fn session_rows(sessions: &[Session]) -> Vec<Row> {
    let mut rows: Vec<Row> = sessions.iter().map(session_row).collect();

    if sessions.iter().any(|session| !session.current) {
        rows.push(row(
            SIGN_OUT_OTHERS,
            tr("ASTRAL_CLOUD_DEVICES_SIGN_OUT_OTHERS"),
            &mana_asset("DoorExitIcon"),
            ROW_DANGER,
        ));
    }

    rows
}

#[optimize(size)]
pub fn model() -> Page {
    let current = sessions::current();

    if current == Sessions::Unknown {
        sessions::load();
    }

    let rows = match current {
        Sessions::Unknown | Sessions::Loading => {
            vec![row(
                "loading",
                tr("ASTRAL_CLOUD_DEVICES_LOADING"),
                "",
                ROW_INFO,
            )]
        }
        Sessions::Failed(message) => vec![
            row(
                "failed",
                tr("ASTRAL_CLOUD_DEVICES_FAILED"),
                "res://ic_mana_warning",
                ROW_INFO,
            )
            .subtitle(message),
        ],
        Sessions::Listed(listed) => session_rows(&listed),
    };

    page(tr("ASTRAL_CLOUD_DEVICES"), vec![section("", rows)])
}

#[optimize(size)]
fn ask_to_sign_out_others() {
    let question = Question {
        title: tr("ASTRAL_CLOUD_DEVICES_SIGN_OUT_OTHERS").into(),
        message: tr("ASTRAL_CLOUD_DEVICES_SIGN_OUT_OTHERS_CONFIRM").into(),
        confirm: tr("ASTRAL_CLOUD_SIGN_OUT").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        destructive: true,
        ..Question::default()
    };
    cloud::ask(Pending::SignOutOthers, &question);
}

#[optimize(size)]
pub fn action(key: &str) -> Option<String> {
    if let Some(id) = key.strip_prefix(SIGN_OUT) {
        sessions::sign_out(id);
        crate::app::refresh_settings();
    } else if key == SIGN_OUT_OTHERS {
        ask_to_sign_out_others();
    }

    None
}
