//! Updates for the patched Android app that replace only astral's own part of it. Discord's files stay
//! installed as they are, so an update is a small download that Android can install without asking.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use super::sideload::RELEASES;
use super::{ROW_SWITCH, astral_update_available, latest_astral_version, row, size_text};

use crate::app::host::{Request, request};
use crate::app::visibility::visible;
use crate::network::http;
use crate::settings::model::Row;
use crate::support::crypto::{hex, sha256};
use crate::support::translations::{tr, tr_with};

pub(super) const SETTING: &str = "self-update";
const UPDATES: &str = "updates";
const TRIED: &str = "selfUpdateTried";
const SHEET: u64 = crate::app::star_prompt::SHEET - 7;
const FOLDER: &str = "part-update";
const PART_FILE: &str = "astral-android-part.apk";
const DESCRIPTION_FILE: &str = "astral-android-part.json";
const DESCRIPTION_LIMIT: u64 = 4096;
const PART_LIMIT: u64 = 256 << 20;
const PIECE: u64 = 4 << 20;
const AWAY_BEFORE_INSTALL: Duration = Duration::from_secs(5);
const START: &str = "part.start";
const INSTALL: &str = "part.install";
const RETRY: &str = "part.retry";
const FULL: &str = "part.full";

/// astral's part of the installed app, as the app itself describes it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Installed {
    pub foundation: String,
    #[serde(default)]
    pub silent: bool,
}

/// The part a release offers.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Offer {
    pub version: String,
    pub foundation: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone)]
enum Step {
    Checking,
    Offered(Offer),
    NeedsEverything,
    Downloading(u64, u64),
    Downloaded(PathBuf),
    Installing,
    Unreachable,
    Refused(PathBuf),
}

struct Job {
    turn: u64,
    version: String,
    step: Step,
}

static JOB: Mutex<Job> = Mutex::new(Job {
    turn: 0,
    version: String::new(),
    step: Step::Checking,
});

fn job() -> MutexGuard<'static, Job> {
    JOB.lock().unwrap_or_else(PoisonError::into_inner)
}

fn begin(version: &str) -> u64 {
    let mut job = job();
    job.turn += 1;
    version.clone_into(&mut job.version);
    job.step = Step::Checking;
    job.turn
}

fn advance(turn: u64, step: Step) -> bool {
    {
        let mut job = job();

        if job.turn != turn {
            return false;
        }

        job.step = step;
    }

    redraw();
    true
}

fn redraw() {
    if crate::app::phoenix_sheets::is_open(SHEET) {
        crate::app::phoenix_sheets::update(SHEET, &spec());
    }
}

#[optimize(size)]
pub fn installed_part(facts: &Value) -> Option<Installed> {
    serde_json::from_value::<Installed>(facts["install"]["part"].clone())
        .ok()
        .filter(|part| !part.foundation.is_empty())
}

/// The offer in a release's description, when it names the wanted version and a sensible size.
#[optimize(size)]
pub fn described_offer(description: &[u8], version: &str) -> Option<Offer> {
    serde_json::from_slice::<Offer>(description)
        .ok()
        .filter(|offer| offer.version == version && (1..=PART_LIMIT).contains(&offer.size))
}

pub fn matches_offer(part: &[u8], offer: &Offer) -> bool {
    part.len() as u64 == offer.size
        && hex(&sha256(part)) == offer.sha256
}

pub fn pieces(size: u64) -> impl Iterator<Item = core::ops::Range<u64>> {
    (0..size.div_ceil(PIECE)).map(move |index| index * PIECE..((index + 1) * PIECE).min(size))
}

fn release_file(version: &str, file: &str) -> String {
    format!("{RELEASES}/download/v{version}/{file}")
}

fn folder() -> Option<PathBuf> {
    crate::app::state::app().map(|current| Path::new(&current.state).join(FOLDER))
}

fn examine(version: &str, installed: &Installed) -> Step {
    let address = release_file(version, DESCRIPTION_FILE);

    let Some(description) = http::fetch_redirected(&address, DESCRIPTION_LIMIT) else {
        return Step::NeedsEverything;
    };

    match described_offer(&description, version) {
        Some(offer) if offer.foundation == installed.foundation => Step::Offered(offer),
        _ => Step::NeedsEverything,
    }
}

fn fetched(offer: &Offer, turn: u64) -> Option<Vec<u8>> {
    let address = release_file(&offer.version, PART_FILE);
    let mut part = Vec::new();

    for piece in pieces(offer.size) {
        if !advance(turn, Step::Downloading(piece.start, offer.size)) {
            return None;
        }

        part.extend(http::fetch_range(&address, &piece)?);
    }

    matches_offer(&part, offer).then_some(part)
}

fn saved(offer: &Offer, turn: u64) -> Option<PathBuf> {
    let folder = folder()?;
    let path = folder.join(format!("{}.apk", offer.version));

    if std::fs::read(&path).is_ok_and(|part| matches_offer(&part, offer)) {
        return Some(path);
    }

    let part = fetched(offer, turn)?;
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).ok()?;
    std::fs::write(&path, part).ok()?;

    Some(path)
}

fn download(offer: Offer, turn: u64) {
    advance(turn, Step::Downloading(0, offer.size));
    crate::support::executor::spawn(move || {
        let step = saved(&offer, turn).map_or(Step::Unreachable, Step::Downloaded);

        if advance(turn, step) && !visible() {
            install_once_away();
        }
    });
}

fn install(turn: u64, part: &Path) {
    let version = job().version.clone();
    crate::app::cloud::local::put(UPDATES, TRIED, Some(json!(version)));
    advance(turn, Step::Installing);

    let started = request(Request::InstallPart {
        path: &part.to_string_lossy(),
    })
    .flag();

    if !started {
        advance(turn, Step::Refused(part.to_owned()));
    }
}

fn downloaded() -> Option<(u64, PathBuf)> {
    let job = job();

    match &job.step {
        Step::Downloaded(part) => Some((job.turn, part.clone())),
        _ => None,
    }
}

fn install_once_away() {
    if downloaded().is_none() {
        return;
    }

    crate::support::executor::spawn(|| {
        std::thread::sleep(AWAY_BEFORE_INSTALL);

        if visible() || !request(Request::CanCloseUnnoticed).flag() {
            return;
        }

        if let Some((turn, part)) = downloaded() {
            install(turn, &part);
        }
    });
}

/// Discord left the screen, so a downloaded part can take its place now.
pub fn discord_left() {
    install_once_away();
}

/// Android finished without installing the part, or the person said no.
pub fn refused() {
    let (turn, part) = {
        let job = job();
        let version = &job.version;

        let Some(part) = folder().map(|folder| folder.join(format!("{version}.apk"))) else {
            return;
        };

        (job.turn, part)
    };

    advance(turn, Step::Refused(part));
}

fn muted(content: &str) -> Value {
    json!({"type": "text", "text": content, "color": "muted"})
}

fn button(label: &str, action: &str) -> Value {
    json!({"type": "buttons", "buttons": [{"label": label, "action": action, "style": "primary"}]})
}

fn items(step: &Step) -> Vec<Value> {
    let full = || button(tr("ASTRAL_PART_FULL_DOWNLOAD"), FULL);

    match step {
        Step::Checking => vec![muted(tr("ASTRAL_REBUILD_CHECKING"))],
        Step::Offered(offer) => vec![
            muted(&tr_with(
                "ASTRAL_PART_READY",
                &[("size", size_text(offer.size))],
            )),
            button(tr("ASTRAL_UPDATE"), START),
        ],
        Step::NeedsEverything => vec![muted(tr("ASTRAL_PART_FULL")), full()],
        Step::Downloading(done, total) => vec![muted(&tr_with(
            "ASTRAL_REBUILD_DOWNLOADING",
            &[("done", size_text(*done)), ("size", size_text(*total))],
        ))],
        Step::Downloaded(_) => vec![
            muted(tr("ASTRAL_PART_WAITING")),
            button(tr("ASTRAL_PART_INSTALL"), INSTALL),
        ],
        Step::Installing => vec![muted(tr("ASTRAL_PART_INSTALLING"))],
        Step::Unreachable => vec![
            muted(tr("ASTRAL_PART_UNREACHABLE")),
            button(tr("ASTRAL_TRY_AGAIN"), RETRY),
        ],
        Step::Refused(_) => vec![
            muted(tr("ASTRAL_PART_REFUSED")),
            button(tr("ASTRAL_TRY_AGAIN"), INSTALL),
            full(),
        ],
    }
}

fn spec() -> Value {
    let (version, step) = {
        let job = job();
        (job.version.clone(), job.step.clone())
    };

    json!({
        "title": tr_with("ASTRAL_DOWNLOAD_VERSION", &[("version", version)]),
        "compact": true,
        "items": items(&step),
    })
}

fn check(version: &str, installed: Installed, then: fn(Offer, u64)) {
    let turn = begin(version);
    let version = version.to_owned();
    crate::support::executor::spawn(move || {
        let step = examine(&version, &installed);

        if advance(turn, step.clone())
            && let Step::Offered(offer) = step
        {
            then(offer, turn);
        }
    });
}

fn act(action: &str, installed: &Installed, links: &[String]) {
    let (turn, version, step) = {
        let job = job();
        (job.turn, job.version.clone(), job.step.clone())
    };

    match (action, step) {
        (START, Step::Offered(offer)) => download(offer, turn),
        (RETRY, Step::Unreachable) => {
            check(&version, installed.clone(), download);
            redraw();
        }
        (INSTALL, Step::Downloaded(part) | Step::Refused(part)) => install(turn, &part),
        (FULL, _) => {
            crate::app::phoenix_sheets::close(SHEET);
            request(Request::OpenFirstUrl { urls: links });
        }
        _ => {}
    }
}

fn is_busy_with(version: &str) -> bool {
    let job = job();

    job.version == version
        && matches!(
            job.step,
            Step::Downloading(..) | Step::Downloaded(_) | Step::Installing
        )
}

/// Offers `version` as astral's part alone, with `links` to the whole app when that isn't enough.
#[optimize(size)]
pub(super) fn open(version: &str, installed: &Installed, links: Vec<String>) -> bool {
    if !is_busy_with(version) {
        check(version, installed.clone(), |_, _| {});
    }

    let installed = installed.clone();
    let events: crate::app::phoenix_sheets::EventHandler =
        Arc::new(move |action: &str, _: &str, ended: bool| {
            if !ended {
                act(action, &installed, &links);
            }
        });

    crate::app::phoenix_sheets::open(SHEET, &spec(), events)
}

fn on() -> bool {
    crate::app::cloud::local::flag(UPDATES, SETTING)
}

#[optimize(size)]
pub(super) fn toggle() {
    crate::app::cloud::local::put(UPDATES, SETTING, (!on()).then_some(json!(true)));
    run_by_itself();
}

/// Downloads a new version in the background when the person wants that. A version is tried once, so one that
/// Android refuses does not close Discord again and again.
pub(super) fn run_by_itself() {
    let version = latest_astral_version();

    if !astral_update_available(&version) {
        remove_leftovers();
        return;
    }

    if !on()
        || is_busy_with(&version)
        || crate::app::cloud::local::text(UPDATES, TRIED) == version
        || request(Request::OnMeteredNetwork).flag()
    {
        return;
    }

    let Some(installed) = own_part().filter(|part| part.silent) else {
        return;
    };

    check(&version, installed, download);
}

fn remove_leftovers() {
    if let Some(folder) = folder().filter(|folder| folder.exists()) {
        let _ = std::fs::remove_dir_all(folder);
    }
}

fn own_part() -> Option<Installed> {
    crate::app::reports::install()["android"]
        .as_bool()
        .unwrap_or_default()
        .then(crate::app::reports::environment_facts)
        .and_then(|facts| installed_part(&facts))
}

#[optimize(size)]
pub(super) fn rows() -> Vec<Row> {
    static SILENT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

    if !SILENT.get_or_init(|| own_part().is_some_and(|part| part.silent)) {
        return Vec::new();
    }

    vec![
        row(
            SETTING,
            tr("ASTRAL_SELF_UPDATE"),
            "res://ic_mana_cloud_download",
            ROW_SWITCH,
        )
        .subtitle(tr("ASTRAL_SELF_UPDATE_SUBTITLE"))
        .on(on()),
    ]
}
