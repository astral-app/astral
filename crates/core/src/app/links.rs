use crate::support::question::{Detail, Question};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::json;

use super::cloud::sent_installs::{self, SentInstall};
use super::{host, questions};
use crate::plugins::lookalikes::plugin_warning;
use crate::plugins::marketplace;
use crate::plugins::repositories::key_label;
use crate::plugins::signers::takeover_warning;

use crate::settings::listing_page::ROUTE as LISTING_ROUTE;

use crate::settings::pages::{
    GENERAL, InstallOutcome, LinkedPackage, catalog_package, failure_text, install_linked,
    known_route, link_package, linked_installed, parse_setup,
};

pub use crate::support::bytes::percent_decoded;
use crate::support::translations::{tr, tr_with};

const SCHEME: &str = "astral://";
const DISCORD_FORMS: [&str; 2] = ["discord://app/astral/", "discord://-/astral/"];
const SETTINGS: &str = "settings";
const LONGEST_WALK: Duration = Duration::from_secs(30);
/// A busy phone answers late. Going on without the answer would press "Back" on the screen that just opened.
const PRESS_ANSWER: Duration = Duration::from_secs(3);
const ANSWER_POLL: Duration = Duration::from_millis(8);
const SCREEN_CHANGE: Duration = Duration::from_secs(3);
const SCREEN_POLL: Duration = Duration::from_millis(100);
const SETTINGS_BUTTON: &str = "you_tab_settings_button";
const PROFILE_BUTTON: &str = "you_bar_profile_button";
const BACK_BUTTON: &str = "nav.back";
const WAY_TO_SETTINGS: [&str; 3] = [SETTINGS_BUTTON, PROFILE_BUTTON, BACK_BUTTON];
const FIRST_SETTINGS_ROW: &str = "settings.row.account";
const DISCORD_SETTINGS_LINK: &str = "discord://-/settings";
const DISCORD_SETTINGS_ROW: &str = "settings.row.";
const DISCORD_SETTINGS_STEPS: u32 = 5;
const REPOSITORY_ROUTE: &str = "repo/add";
const URL_ROUTE: &str = "install/url";
const DEV_PAIR_ROUTE: &str = "dev/pair";
const SETUP_ROUTE: &str = "setup";
const SYNC_KEY_ROUTE: &str = "sync-key";
const THEME_ROUTE: &str = "theme";
const CARD_QUERY: &str = "?open=astral";
const ADDON_ROUTE: &str = "addon/";
const SITE_ADDONS: &str = "https://astral.llc/addons/";
const SETUP_LISTED: usize = 6;
const WARNING_ICON: &str = "res://ic_mana_warning";
const CATALOG_WAIT: Duration = Duration::from_secs(8);

const KINDS: [&str; 8] = [
    "plugin",
    "theme",
    "icon-pack",
    "emoji-pack",
    "font-pack",
    "sound-pack",
    "shader",
    "bundle",
];

static EARLY: Mutex<Option<String>> = Mutex::new(None);
static WALKS: AtomicU64 = AtomicU64::new(0);

/// The way to one screen, button by button. A newer one or its time limit ends it.
#[derive(Clone, Copy)]
struct Walk {
    number: u64,
    until: Instant,
}

impl Walk {
    fn start() -> Self {
        Self {
            number: WALKS.fetch_add(1, Ordering::Relaxed) + 1,
            until: Instant::now() + LONGEST_WALK,
        }
    }

    fn is_over(self) -> bool {
        WALKS.load(Ordering::Relaxed) != self.number || Instant::now() >= self.until
    }
}

pub fn is_kind(kind: &str) -> bool {
    KINDS.contains(&kind)
}

pub fn install_target(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix(SCHEME)?;
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let mut parts = rest.trim_matches('/').split('/');

    let (Some("install"), Some(kind), Some(identifier), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };

    (KINDS.contains(&kind) && valid_identifier(identifier))
        .then(|| (kind.to_owned(), identifier.to_owned()))
}

fn valid_identifier(identifier: &str) -> bool {
    !identifier.is_empty()
        && identifier
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}

/// The addon whose page `url` asks for, as `astral://addon/<id>`.
pub fn addon_page(url: &str) -> Option<&str> {
    route(url)?
        .strip_prefix(ADDON_ROUTE)
        .filter(|identifier| valid_identifier(identifier))
}

/// The same page of an addon on astral.llc, in the form this app opens.
pub fn from_the_site(url: &str) -> Option<String> {
    let path = url.strip_prefix(SITE_ADDONS)?;
    let link = format!("{SCHEME}{ADDON_ROUTE}{path}");

    addon_page(&link).is_some().then_some(link)
}

/// Opens what another app sent here: an astral link, or the astral.llc page of an addon.
pub fn open_from_outside(url: &str) -> bool {
    from_the_site(url).map_or_else(|| open(url), |link| open(&link))
}

/// The addon that **Open in astral** on a card in Discord asks for. Discord allows only web addresses there.
pub fn from_card(url: &str) -> Option<String> {
    from_the_site(url.strip_suffix(CARD_QUERY)?)
}

pub fn open_from_card(url: &str) -> bool {
    from_card(url).is_some_and(|link| open(&link))
}

pub fn settings_routes(url: &str) -> Option<Vec<String>> {
    let rest = url.strip_prefix(SCHEME)?;
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let mut parts = rest
        .trim_matches('/')
        .split('/')
        .filter(|part| !part.is_empty());

    if parts.next() != Some(SETTINGS) {
        return None;
    }

    let routes: Vec<String> = parts.map(str::to_owned).collect();

    Some(if routes.is_empty() {
        vec![String::new()]
    } else {
        routes
    })
}

fn open_settings(mut routes: Vec<String>) {
    if !routes.iter().all(|route| known_route(route)) {
        host::toast(
            tr("ASTRAL_LINK_UNKNOWN_PAGE"),
            tr("ASTRAL_LINK_UNKNOWN_PAGE_DETAIL"),
        );
        routes = vec![GENERAL.to_owned()];
    }

    let walk = Walk::start();
    crate::support::executor::spawn(move || open_when_ready(routes, walk));
}

fn open_when_ready(routes: Vec<String>, walk: Walk) {
    if walk.is_over() {
        return;
    }

    if settings_ready() && crate::settings::navigator::open_routes(&routes) {
        return;
    }

    let way = WAY_TO_SETTINGS.map(str::to_owned).to_vec();
    let navigations = crate::wire::pages::navigations();

    ask_first(walk, way, 0, Ask::Press, move |pressed| {
        let next = NextScreen::after(pressed.as_deref(), None, navigations);
        next.wait(walk, move || open_when_ready(routes, walk));
    });
}

fn settings_ready() -> bool {
    crate::wire::pages::push_blocker().is_none()
}

#[derive(Clone, Copy)]
enum Ask {
    Press,
    Find,
}

fn ask_first(
    walk: Walk,
    candidates: Vec<String>,
    step: usize,
    ask: Ask,
    then: impl FnOnce(Option<String>) + Send + 'static,
) {
    if walk.is_over() {
        return;
    }

    let Some(wanted) = candidates.get(step).cloned() else {
        then(None);
        return;
    };

    let count = super::press_outcome::count();

    let request = || {
        crate::lua::host::platform_flag(crate::lua::host::platform_call::Call::PressNode {
            wanted: &wanted,
            prefix: wanted == DISCORD_SETTINGS_ROW,
            after: 0.0,
            label: "",
        })
    };

    let answers = match ask {
        Ask::Press => request(),
        Ask::Find => super::press_outcome::locate(request),
    };

    let patience = if answers {
        PRESS_ANSWER
    } else {
        Duration::ZERO
    };

    answer_by(Instant::now() + patience, count, move |matched| {
        if matched {
            then(Some(wanted));
        } else {
            ask_first(walk, candidates, step + 1, ask, then);
        }
    });
}

fn answer_by(limit: Instant, count: u64, then: impl FnOnce(bool) + Send + 'static) {
    match super::press_outcome::answer_since(count) {
        Some(matched) => then(matched),
        None if Instant::now() >= limit => then(false),
        None => crate::support::executor::after(ANSWER_POLL, move || {
            answer_by(limit, count, then);
        }),
    }
}

struct NextScreen {
    signs: Vec<String>,
    navigations: Option<u64>,
    settings: bool,
    limit: Instant,
}

impl NextScreen {
    fn after(pressed: Option<&str>, row: Option<&str>, navigations: u64) -> Self {
        let rows = [FIRST_SETTINGS_ROW, DISCORD_SETTINGS_ROW];

        let signs = match pressed {
            Some(SETTINGS_BUTTON) => row.into_iter().chain(rows).collect(),
            Some(PROFILE_BUTTON) => vec![SETTINGS_BUTTON],
            _ => WAY_TO_SETTINGS.to_vec(),
        };

        Self {
            signs: signs.into_iter().map(str::to_owned).collect(),
            navigations: (pressed == Some(BACK_BUTTON)).then_some(navigations),
            settings: pressed == Some(SETTINGS_BUTTON) && row.is_none(),
            limit: Instant::now() + SCREEN_CHANGE,
        }
    }

    fn may_be_there(&self) -> bool {
        self.navigations
            .is_none_or(|before| crate::wire::pages::navigations() != before)
            && (!self.settings || settings_ready())
    }

    fn wait(self, walk: Walk, then: impl FnOnce() + Send + 'static) {
        if Instant::now() >= self.limit {
            then();
            return;
        }

        if !self.may_be_there() {
            self.wait_again(walk, then);
            return;
        }

        ask_first(walk, self.signs.clone(), 0, Ask::Find, move |found| {
            if found.is_some() {
                then();
            } else {
                self.wait_again(walk, then);
            }
        });
    }

    fn wait_again(self, walk: Walk, then: impl FnOnce() + Send + 'static) {
        crate::support::executor::after(SCREEN_POLL, move || self.wait(walk, then));
    }
}

pub fn discord_settings_page(url: &str) -> Option<String> {
    let rest = url.strip_prefix(DISCORD_SETTINGS_LINK)?;
    let rest = rest.split(['?', '#']).next().unwrap_or_default();

    if !rest.is_empty() && !rest.starts_with('/') {
        return None;
    }

    Some(rest.trim_matches('/').to_owned())
}

pub fn open_discord_settings(page: &str) {
    let row = (!page.is_empty()).then(|| format!("{DISCORD_SETTINGS_ROW}{page}"));
    walk_to_discord_settings(row, DISCORD_SETTINGS_STEPS, Walk::start());
}

fn walk_to_discord_settings(row: Option<String>, steps: u32, walk: Walk) {
    if steps == 0 {
        return;
    }

    let candidates = row
        .iter()
        .cloned()
        .chain(WAY_TO_SETTINGS.iter().map(|&wanted| wanted.to_owned()))
        .collect();
    let navigations = crate::wire::pages::navigations();

    ask_first(walk, candidates, 0, Ask::Press, move |pressed| {
        let Some(pressed) = pressed else {
            return;
        };

        let destination = row.as_deref().unwrap_or(SETTINGS_BUTTON);

        if pressed != destination {
            let next = NextScreen::after(Some(&pressed), row.as_deref(), navigations);
            next.wait(walk, move || walk_to_discord_settings(row, steps - 1, walk));
        }
    });
}

fn route(url: &str) -> Option<&str> {
    let rest = url.strip_prefix(SCHEME)?;

    Some(
        rest.split(['?', '#'])
            .next()
            .unwrap_or_default()
            .trim_matches('/'),
    )
}

pub fn query(url: &str, name: &str) -> Option<String> {
    let query = url.split_once('?')?.1.split('#').next().unwrap_or_default();

    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| percent_decoded(value))
}

fn handles(url: &str) -> bool {
    install_target(url).is_some()
        || addon_page(url).is_some()
        || matches!(
            route(url),
            Some(
                REPOSITORY_ROUTE
                    | URL_ROUTE
                    | DEV_PAIR_ROUTE
                    | SETUP_ROUTE
                    | SYNC_KEY_ROUTE
                    | THEME_ROUTE
            )
        )
}

pub fn astral_form(url: &str) -> std::borrow::Cow<'_, str> {
    DISCORD_FORMS
        .iter()
        .find_map(|form| url.strip_prefix(form))
        .map_or(url.into(), |rest| format!("{SCHEME}{rest}").into())
}

pub fn open(url: &str) -> bool {
    if let Some(key) = crate::lua::host::intents::key_of(url) {
        if !crate::settings::pages::everywhere::open_shortcut(key) {
            crate::lua::host::intents::invoke(key);
        }

        return true;
    }

    let url = &*astral_form(url);

    if let Some(routes) = settings_routes(url) {
        open_settings(routes);
        return true;
    }

    if !handles(url) {
        return false;
    }

    if !super::started() {
        *EARLY
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(url.to_owned());
        return true;
    }

    prompt(url);

    true
}

pub fn open_early() {
    let early = EARLY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take();

    if let Some(url) = early {
        prompt(&url);
    }
}

fn confirm(
    title: &str,
    message: &str,
    icon: &str,
    subtitle: &str,
    details: Vec<Detail>,
    action: &str,
    answer: impl FnOnce(bool) + Send + 'static,
) {
    let question = Question {
        title: title.into(),
        message: message.into(),
        icon: icon.into(),
        subtitle: subtitle.into(),
        details,
        confirm: action.into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        ..Question::default()
    };

    questions::ask(&question, answer);
}

fn on_yes(accepted: impl FnOnce() + Send + 'static) -> impl FnOnce(bool) + Send + 'static {
    move |yes| {
        if yes {
            accepted();
        }
    }
}

fn prompt_repository(url: &str) {
    let (Some(source), Some(key)) = (query(url, "url"), query(url, "key")) else {
        host::toast(tr("ASTRAL_LINK_REPOSITORY_INVALID"), "");
        return;
    };

    let name = query(url, "name").unwrap_or_default();

    if !crate::plugins::repositories::valid_url(&source)
        || !crate::plugins::repositories::valid_key(&key)
    {
        host::toast(tr("ASTRAL_LINK_REPOSITORY_INVALID"), "");
        return;
    }

    let shown = if name.trim().is_empty() {
        source.clone()
    } else {
        name.clone()
    };

    let details = vec![
        Detail::new(
            "res://ic_mana_link",
            tr_with("ASTRAL_LINK_REPOSITORY_SOURCE", &[("url", source.clone())]),
        ),
        Detail::new(
            "res://ic_mana_key",
            crate::plugins::repositories::key_label(&key),
        ),
    ];
    confirm(
        &tr_with("ASTRAL_LINK_REPOSITORY_TITLE", &[("name", shown)]),
        tr("ASTRAL_LINK_REPOSITORY_MESSAGE"),
        "res://ic_mana_shop",
        "",
        details,
        tr("ASTRAL_LINK_REPOSITORY_ADD"),
        on_yes(move || add_repository(&source, &key, &name)),
    );
}

fn prompt_dev_pair(url: &str) {
    if !super::dev_server::developer_mode() {
        host::toast(tr("ASTRAL_LINK_DEV_PAIR_DEVELOPER_MODE"), "");
        return;
    }

    if let Some(code) = query(url, "studio") {
        return prompt_studio_pair(code.to_ascii_uppercase());
    }

    let fallback = query(url, "fallback").unwrap_or_default();
    let pairing = query(url, "bridge")
        .zip(query(url, "token"))
        .and_then(|(bridge, token)| super::dev_relay::parse_bridge(&bridge, &fallback, &token));

    let Some(pairing) = pairing else {
        host::toast(tr("ASTRAL_LINK_DEV_PAIR_INVALID"), "");
        return;
    };

    let address = format!("{}:{}", pairing.host, pairing.port);
    confirm(
        tr("ASTRAL_LINK_DEV_PAIR_TITLE"),
        &tr_with(
            "ASTRAL_LINK_DEV_PAIR_MESSAGE",
            &[("address", address.clone())],
        ),
        "res://ic_mana_link",
        "",
        Vec::new(),
        tr("ASTRAL_LINK_DEV_PAIR"),
        on_yes(move || {
            super::dev_relay::pair(pairing);
            host::toast(
                &tr_with("ASTRAL_LINK_DEV_PAIRED", &[("address", address)]),
                "",
            );
        }),
    );
}

fn prompt_studio_pair(code: String) {
    if !super::dev_rtc::valid_code(&code) {
        host::toast(tr("ASTRAL_LINK_DEV_PAIR_INVALID"), "");
        return;
    }

    confirm(
        tr("ASTRAL_LINK_STUDIO_PAIR_TITLE"),
        &tr_with("ASTRAL_LINK_STUDIO_PAIR_MESSAGE", &[("code", code.clone())]),
        "res://ic_mana_link",
        "",
        Vec::new(),
        tr("ASTRAL_LINK_DEV_PAIR"),
        on_yes(move || {
            super::dev_rtc::pair(code);
            host::toast(tr("ASTRAL_LINK_STUDIO_PAIRING"), "");
        }),
    );
}

fn prompt_url(url: &str) {
    let Some(base) = query(url, "url") else {
        host::toast(tr("ASTRAL_LINK_URL_FAILED"), "");
        return;
    };

    crate::support::executor::spawn(move || match marketplace::probe_url_package(&base) {
        Ok(mut found) => {
            let name = found
                .package
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let description = found
                .package
                .get("description")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let mut details = vec![
                Detail::new(
                    "res://ic_mana_shield",
                    tr_with("ASTRAL_LINK_SIGNED_BY", &[("name", found.signer.clone())]),
                ),
                Detail::new("res://ic_mana_key", key_label(&found.key)),
            ];
            let identifier = found.package["id"].as_str().unwrap_or_default();

            if let Some(warning) = takeover_warning(&name, identifier, &found.key) {
                details.push(Detail::new(WARNING_ICON, warning));
                found.package["takes_over"] = json!(true);
            }

            if let Some(warning) = plugin_warning(&name, Some(&found.key)) {
                details.push(Detail::new(WARNING_ICON, warning));
            }

            let package = found.package;
            confirm(
                &tr_with("ASTRAL_LINK_INSTALL_TITLE", &[("name", name)]),
                &description,
                "res://ic_mana_puzzle_piece",
                "",
                details,
                tr("ASTRAL_LINK_INSTALL"),
                on_yes(move || install_url_package(&package)),
            );
        }
        Err(failure) => host::toast(tr("ASTRAL_LINK_URL_FAILED"), &failure),
    });
}

/// Looks at once, then again after each step that may bring what is missing.
pub fn find_after<T>(find: impl Fn() -> Option<T>, steps: &[&dyn Fn()]) -> Option<T> {
    find().or_else(|| {
        steps.iter().find_map(|step| {
            step();
            find()
        })
    })
}

fn find_in_catalog<T>(find: impl Fn() -> Option<T>) -> Option<T> {
    find_after(
        find,
        &[
            &|| {
                host::toast(tr("ASTRAL_LOADING_THE_CATALOG"), "");
                marketplace::wait_for_any_catalog(CATALOG_WAIT);
            },
            &|| marketplace::refresh_catalog_and_wait(CATALOG_WAIT),
        ],
    )
}

fn say_not_found(identifier: &str) {
    let error = marketplace::error();

    if error.is_empty() {
        host::toast(tr("ASTRAL_LINK_UNKNOWN_ADDON"), identifier);
    } else {
        host::toast(tr("ASTRAL_COULD_NOT_LOAD_THE_CATALOG"), &error);
    }
}

type NamedAddon = (String, String, Detail);

fn addon_detail(package: LinkedPackage) -> Detail {
    match package.warning {
        Some(warning) => Detail::new(WARNING_ICON, format!("{}: {warning}", package.name)),
        None => Detail::new("res://ic_mana_puzzle_piece", package.name),
    }
}

/// The addons the catalog lists, with those that copy a trusted name first.
fn listed_addons(addons: &[(String, String)]) -> Vec<NamedAddon> {
    let mut listed: Vec<(bool, NamedAddon)> = addons
        .iter()
        .filter_map(|(kind, identifier)| {
            let package = link_package(kind, identifier)?;
            let warned = package.warning.is_some();
            Some((
                warned,
                (kind.clone(), identifier.clone(), addon_detail(package)),
            ))
        })
        .collect();
    listed.sort_by_key(|(warned, _)| !warned);

    listed.into_iter().map(|(_, addon)| addon).collect()
}

fn name_details(addons: &[NamedAddon]) -> Vec<Detail> {
    let mut details: Vec<Detail> = addons
        .iter()
        .take(SETUP_LISTED)
        .map(|(_, _, detail)| detail.clone())
        .collect();

    if addons.len() > SETUP_LISTED {
        details.push(Detail::new(
            "res://ic_mana_more_horizontal",
            tr_with(
                "ASTRAL_SETUP_MORE",
                &[("count", (addons.len() - SETUP_LISTED).to_string())],
            ),
        ));
    }

    details
}

fn sent_detail() -> Detail {
    Detail::new(
        "res://ic_mana_laptop_phone",
        tr("ASTRAL_LINK_SENT_FROM_WEBSITE"),
    )
}

/// Asks about the addons their owner sent here from the website. Nothing installs without a yes.
pub fn prompt_sent(sent: &[SentInstall]) {
    let wanted: Vec<(String, String)> = sent
        .iter()
        .map(|install| (install.kind.clone(), install.id.clone()))
        .collect();
    let known =
        find_in_catalog(|| Some(listed_addons(&wanted)).filter(|all| all.len() == wanted.len()))
            .unwrap_or_else(|| listed_addons(&wanted));

    if known.is_empty() || questions::any_open() {
        return;
    }

    sent_installs::remember_asked(sent);
    let addons: Vec<(String, String)> = known
        .iter()
        .map(|(kind, identifier, _)| (kind.clone(), identifier.clone()))
        .collect();

    if let [(kind, identifier)] = addons.as_slice()
        && let Some(package) = link_package(kind, identifier)
    {
        confirm_package(package, vec![sent_detail()], move |install| {
            answer_sent(addons, install);
        });
        return;
    }

    let count = addons.len().to_string();
    let mut details = vec![sent_detail()];
    details.extend(name_details(&known));
    confirm(
        &tr_with("ASTRAL_SETUP_TITLE", &[("count", count)]),
        "",
        "res://ic_mana_shop",
        "",
        details,
        tr("ASTRAL_LINK_INSTALL"),
        move |install| answer_sent(addons, install),
    );
}

fn answer_sent(mut addons: Vec<(String, String)>, install: bool) {
    let settled = addons.clone();
    crate::support::executor::spawn(move || {
        for (kind, identifier) in settled {
            sent_installs::settle(&kind, &identifier);
        }
    });

    if !install {
        return;
    }

    if addons.len() == 1 {
        let (kind, identifier) = addons.remove(0);
        install_package(kind, identifier);
    } else {
        crate::support::executor::spawn(move || install_setup(addons, 0));
    }
}

fn prompt_setup(url: &str) {
    let Some(addons) = parse_setup(url) else {
        host::toast(tr("ASTRAL_SETUP_INVALID"), "");
        return;
    };

    crate::support::executor::spawn(move || {
        let wanted: Vec<(String, String)> = addons
            .into_iter()
            .filter(|(kind, identifier)| !linked_installed(kind, identifier))
            .collect();

        if wanted.is_empty() {
            host::toast(tr("ASTRAL_SETUP_NOTHING_NEW"), "");
            return;
        }

        let missing = find_in_catalog(|| {
            Some(listed_addons(&wanted)).filter(|all| all.len() == wanted.len())
        })
        .unwrap_or_else(|| listed_addons(&wanted));

        if missing.is_empty() {
            say_not_found(&wanted[0].1);
            return;
        }

        let details = name_details(&missing);
        let count = missing.len().to_string();
        let addons: Vec<(String, String)> = missing
            .into_iter()
            .map(|(kind, identifier, _)| (kind, identifier))
            .collect();
        confirm(
            &tr_with("ASTRAL_SETUP_TITLE", &[("count", count)]),
            tr("ASTRAL_SETUP_MESSAGE"),
            "res://ic_mana_shop",
            "",
            details,
            tr("ASTRAL_LINK_INSTALL"),
            on_yes(move || {
                crate::support::executor::spawn(move || install_setup(addons, 0));
            }),
        );
    });
}

fn install_setup(mut addons: Vec<(String, String)>, installed: usize) {
    let Some((kind, identifier)) = (!addons.is_empty()).then(|| addons.remove(0)) else {
        host::toast(
            &tr_with(
                "ASTRAL_SETUP_INSTALLED",
                &[("count", installed.to_string())],
            ),
            "",
        );
        return;
    };

    install_linked(
        &kind,
        &identifier,
        Box::new(move |outcome| {
            let added = usize::from(outcome == InstallOutcome::Installed);
            crate::support::executor::spawn(move || install_setup(addons, installed + added));
        }),
    );
}

fn say_installed(name: &str, outcome: InstallOutcome) {
    let (key, detail) = match outcome {
        InstallOutcome::Installed => ("ASTRAL_LINK_INSTALLED", String::new()),
        InstallOutcome::Failed(reason) => ("ASTRAL_LINK_INSTALL_FAILED", failure_text(&reason)),
        InstallOutcome::Declined => return,
    };

    host::toast(&tr_with(key, &[("name", name.to_owned())]), &detail);
}

fn prompt(url: &str) {
    match route(url) {
        Some(SETUP_ROUTE) => return prompt_setup(url),
        Some(SYNC_KEY_ROUTE) => {
            return super::cloud::lock::use_code(&query(url, "code").unwrap_or_default());
        }
        Some(THEME_ROUTE) => return super::theme_prompt::open_link(url),
        Some(REPOSITORY_ROUTE) => return prompt_repository(url),
        Some(URL_ROUTE) => return prompt_url(url),
        Some(DEV_PAIR_ROUTE) => return prompt_dev_pair(url),
        _ => {}
    }

    if let Some(identifier) = addon_page(url) {
        let identifier = identifier.to_owned();
        crate::support::executor::spawn(move || open_addon_page(&identifier));
        return;
    }

    let Some((kind, identifier)) = install_target(url) else {
        return;
    };

    crate::support::executor::spawn(move || prompt_package(kind, identifier));
}

pub fn open_on_the_site(identifier: &str) {
    host::request(host::Request::OpenUrl {
        url: &format!("{SITE_ADDONS}{identifier}"),
    });
}

/// Copies the link to an addon's page, which Discord shows as a card with a button that opens it in astral.
pub fn copy_site_link(identifier: &str) {
    host::request(host::Request::WriteClipboard {
        value: &format!("{SITE_ADDONS}{identifier}"),
    });
    host::toast(tr("ASTRAL_LINK_COPIED"), "");
}

fn open_addon_page(identifier: &str) {
    let listed = || {
        KINDS
            .iter()
            .find(|kind| catalog_package(kind, identifier).is_some())
    };

    match find_in_catalog(listed) {
        Some(kind) => open_settings(vec![format!("{LISTING_ROUTE}{kind}.{identifier}")]),
        None => open_on_the_site(identifier),
    }
}

fn prompt_package(kind: String, identifier: String) {
    let Some(package) = find_in_catalog(|| link_package(&kind, &identifier)) else {
        say_not_found(&identifier);
        return;
    };

    confirm_package(
        package,
        Vec::new(),
        on_yes(move || install_package(kind, identifier)),
    );
}

fn confirm_package(
    package: LinkedPackage,
    mut details: Vec<Detail>,
    answer: impl FnOnce(bool) + Send + 'static,
) {
    details.extend(
        package
            .warning
            .map(|warning| Detail::new(WARNING_ICON, warning)),
    );
    details.extend([
        Detail::new("res://ic_mana_shop", tr("ASTRAL_LINK_FROM_MARKETPLACE")),
        Detail::new(
            "res://ic_mana_shield",
            tr_with("ASTRAL_LINK_SIGNED_BY", &[("name", package.signer)]),
        ),
    ]);

    let question = Question {
        title: tr_with("ASTRAL_LINK_INSTALL_TITLE", &[("name", package.name)]),
        message: package.description,
        icon: package.icon,
        subtitle: package.byline,
        details,
        confirm: tr("ASTRAL_LINK_INSTALL").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        ..Question::default()
    };

    questions::ask(&question, answer);
}

fn add_repository(url: &str, key: &str, name: &str) {
    let current = crate::plugins::repositories::trusted();

    let Some(updated) = crate::plugins::repositories::added(current, url, key, name) else {
        host::toast(tr("ASTRAL_LINK_REPOSITORY_INVALID"), "");
        return;
    };

    let shown = updated
        .last()
        .map(|repository| repository.name.clone())
        .unwrap_or_default();
    crate::settings::pages::store_value(
        crate::plugins::repositories::SETTING,
        crate::plugins::repositories::encode(&updated),
    );
    marketplace::refresh_catalog();
    host::toast(
        &tr_with("ASTRAL_LINK_REPOSITORY_ADDED", &[("name", shown)]),
        "",
    );
}

fn install_url_package(package: &serde_json::Value) {
    let name = package["name"].as_str().unwrap_or_default().to_owned();
    crate::settings::pages::install_package(
        package,
        "plugin",
        Box::new(move |outcome| say_installed(&name, outcome)),
    );
}

fn install_package(kind: String, identifier: String) {
    crate::support::executor::spawn(move || {
        let name = link_package(&kind, &identifier)
            .map(|package| package.name)
            .unwrap_or_default();
        install_linked(
            &kind,
            &identifier,
            Box::new(move |outcome| say_installed(&name, outcome)),
        );
    });
}
