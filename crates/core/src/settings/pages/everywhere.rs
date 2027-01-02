use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;

use astral_search_rank::{Entry, contains_query, rank_scored, word_score};

use super::{
    BUILT_IN_ROW, PLUGIN_ROUTE, PLUGIN_SETTINGS_ROUTE, ROW_INFO, ROW_LINK, array, category,
    declared_page, flag, has_plugin_settings, mana_asset, pack_state, page, placed_row,
    plugin_enabled, plugin_icon, plugins, query, row, search_toolbar, section, setting_entries,
    string,
};

use crate::app::recovery::Reason;
use crate::lua::host::intents::{self, BuiltIn};
use crate::lua::host::keys::{self, KeyCommand};
use crate::plugins::bundles::is_part;
use crate::plugins::listing_texts;
use crate::settings::model::{Page, Row};
use crate::support::translations::tr;

pub const ROUTE: &str = "search";
pub const SHORTCUT: &str = "astral/search";
pub const SAFE_START: &str = "astral/safe-start";
const LINK: &str = "astral://settings/search";
const KEY_COMMAND: u64 = u64::MAX;
const SEARCH: &str = "everywhere";
const OPEN: &str = "open:";
const SHOWN_PER_SECTION: usize = 8;
const DECLARED_ROUTES: [&str; 2] = [super::GENERAL, "updates"];

const PACKS: [(&str, &str, &str); 7] = [
    ("themes", "ASTRAL_THEMES", "PaintPaletteIcon"),
    ("icon_packs", "ASTRAL_ICON_PACKS", "ImageIcon"),
    ("emoji_packs", "ASTRAL_EMOJI_PACKS", "ReactionIcon"),
    ("font_packs", "ASTRAL_FONTS", "LettersIcon"),
    ("sound_packs", "ASTRAL_SOUNDS", "MusicIcon"),
    ("shaders", "ASTRAL_SHADERS", "SparklesIcon"),
    ("bundles", "ASTRAL_BUNDLES", "MagicWandIcon"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Pages,
    Addons,
    Settings,
    Commands,
}

impl Group {
    const ALL: [Self; 4] = [Self::Pages, Self::Addons, Self::Settings, Self::Commands];

    fn title(self) -> &'static str {
        match self {
            Self::Pages => "ASTRAL_PAGES",
            Self::Addons => "ASTRAL_ADDONS",
            Self::Settings => "ASTRAL_SETTINGS",
            Self::Commands => "ASTRAL_COMMANDS",
        }
    }
}

static CANDIDATES: Mutex<Option<Arc<Vec<Candidate>>>> = Mutex::new(None);

struct Candidate {
    group: Group,
    name: String,
    id: String,
    description: String,
    build: Box<dyn Fn() -> Row + Send + Sync>,
}

#[optimize(size)]
fn opening(route: &str, title: &str, icon: &str, subtitle: &str) -> Row {
    row(&format!("{OPEN}{route}"), title, icon, ROW_LINK).subtitle(subtitle.to_owned())
}

#[optimize(size)]
fn page_candidates() -> Vec<Candidate> {
    array(&category(), "rows")
        .into_iter()
        .map(|entry| {
            let name = string(&entry, "title");

            Candidate {
                group: Group::Pages,
                id: string(&entry, "key"),
                description: String::new(),
                build: Box::new({
                    let name = name.clone();
                    move || opening(&string(&entry, "key"), &name, &string(&entry, "icon"), "")
                }),
                name,
            }
        })
        .collect()
}

#[optimize(size)]
fn declared_candidates() -> Vec<Candidate> {
    DECLARED_ROUTES
        .iter()
        .flat_map(|route| declared_page(route, super::context()).sections)
        .flat_map(|section| section.rows)
        .filter(|row| row.kind != ROW_INFO && !row.key.contains(BUILT_IN_ROW))
        .map(|row| Candidate {
            group: Group::Settings,
            name: row.title.clone(),
            id: row.key.clone(),
            description: row.subtitle.clone(),
            build: Box::new(move || row.clone()),
        })
        .collect()
}

#[optimize(size)]
fn addon_candidates(installed: &[Value]) -> Vec<Candidate> {
    let plugins = installed
        .iter()
        .filter(|plugin| !flag(plugin, "internal"))
        .cloned()
        .map(|plugin| Candidate {
            group: Group::Addons,
            name: listing_texts::name(&plugin),
            id: string(&plugin, "id"),
            description: listing_texts::searchable(&plugin),
            build: Box::new(move || {
                let route = if plugin_enabled(&plugin) && has_plugin_settings(&plugin) {
                    PLUGIN_SETTINGS_ROUTE
                } else {
                    PLUGIN_ROUTE
                };

                opening(
                    &format!("{route}{}", string(&plugin, "id")),
                    &listing_texts::name(&plugin),
                    &plugin_icon(&plugin),
                    &listing_texts::description(&plugin),
                )
            }),
        });
    let state = pack_state();
    let packs = PACKS.iter().flat_map(|(kind, title, icon)| {
        let listed = array(&state, kind);

        listed
            .into_iter()
            .filter(|pack| !is_part(pack))
            .map(move |pack| {
                let name = listing_texts::name(&pack);

                Candidate {
                    group: Group::Addons,
                    id: string(&pack, "id"),
                    description: tr(title).to_owned(),
                    build: Box::new({
                        let name = name.clone();
                        move || opening("design", &name, &mana_asset(icon), tr(title))
                    }),
                    name,
                }
            })
    });

    plugins.chain(packs).collect()
}

#[optimize(size)]
fn setting_candidates(installed: &[Value]) -> Vec<Candidate> {
    installed
        .iter()
        .filter(|plugin| plugin_enabled(plugin))
        .flat_map(|plugin| {
            let identifier = string(plugin, "id");
            let owner = listing_texts::name(plugin);

            setting_entries(plugin)
                .into_iter()
                .filter(|(entry, _)| string(entry, "notice").is_empty())
                .map(move |(entry, text)| {
                    let identifier = identifier.clone();
                    let owner = owner.clone();

                    Candidate {
                        group: Group::Settings,
                        name: string(&entry, "title"),
                        id: String::new(),
                        description: format!("{} {owner}", string(&entry, "subtitle")),
                        build: Box::new(move || {
                            placed_row(&identifier, &entry, text).subtitle(owner.clone())
                        }),
                    }
                })
        })
        .collect()
}

#[optimize(size)]
fn command_candidates() -> Vec<Candidate> {
    let Value::Array(listed) = crate::lua::host::http::command_list() else {
        return Vec::new();
    };

    listed
        .into_iter()
        .map(|command| Candidate {
            group: Group::Commands,
            name: format!("/{}", string(&command, "name")),
            id: String::new(),
            description: string(&command, "description"),
            build: Box::new(move || super::commands::row_of(&command)),
        })
        .collect()
}

pub fn forget() {
    *CANDIDATES.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

fn candidates() -> Arc<Vec<Candidate>> {
    let known = CANDIDATES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();

    known.unwrap_or_else(|| {
        let found = Arc::new(every_candidate());
        *CANDIDATES.lock().unwrap_or_else(PoisonError::into_inner) = Some(found.clone());
        found
    })
}

#[optimize(size)]
fn every_candidate() -> Vec<Candidate> {
    let installed = plugins();
    let mut found = page_candidates();
    found.extend(addon_candidates(&installed));
    found.extend(setting_candidates(&installed));
    found.extend(declared_candidates());
    found.extend(command_candidates());
    found
}

#[optimize(size)]
fn ranked(query: &str, all: &[Candidate]) -> Vec<usize> {
    let needle = query.trim().trim_start_matches('/').to_lowercase();
    let entries: Vec<Entry> = all
        .iter()
        .map(|candidate| Entry {
            name: &candidate.name,
            id: &candidate.id,
            description: &candidate.description,
            authors: "",
            popularity: 0.0,
        })
        .collect();
    let mut order: Vec<usize> = rank_scored(query, &entries, &|_| 0.0)
        .into_iter()
        .filter(|index| {
            let entry = &entries[*index];
            contains_query(query, entry) || word_score(query, entry) >= 1.0
        })
        .collect();
    order.sort_by_key(|index| {
        let name = entries[*index].name.trim_start_matches('/').to_lowercase();

        match (name.starts_with(&needle), name.contains(&needle)) {
            (true, _) => 0,
            (false, true) => 1,
            _ => 2,
        }
    });
    order
}

#[optimize(size)]
pub fn model() -> Page {
    let query = query(SEARCH);

    let all = if query.trim().is_empty() {
        let commands = command_candidates();
        Arc::new(page_candidates().into_iter().chain(commands).collect())
    } else {
        candidates()
    };

    let order = ranked(&query, &all);
    let sections = Group::ALL
        .iter()
        .filter_map(|group| {
            let rows: Vec<Row> = order
                .iter()
                .map(|index| &all[*index])
                .filter(|candidate| candidate.group == *group)
                .take(SHOWN_PER_SECTION)
                .map(|candidate| (candidate.build)())
                .collect();

            (!rows.is_empty()).then(|| section(tr(group.title()), rows))
        })
        .collect::<Vec<_>>();
    let nothing = sections.is_empty();
    let mut found = with_field(page(tr("ASTRAL_SEARCH"), sections));

    if nothing {
        found.empty = Some(super::empty::no_results());
    }

    found
}

#[optimize(size)]
fn with_field(mut page: Page) -> Page {
    page.toolbar = Some(search_toolbar(
        SEARCH,
        "ASTRAL_SEARCH_EVERYWHERE",
        Vec::new(),
    ));

    page
}

#[optimize(size)]
pub fn searchable(page: impl FnOnce() -> Page) -> Page {
    if query(SEARCH).trim().is_empty() {
        return with_field(page());
    }

    Page {
        title: "astral".to_owned(),
        ..model()
    }
}

pub fn start_over() {
    super::search(SEARCH, "");
}

fn open() {
    crate::app::links::open(LINK);
}

#[optimize(size)]
pub fn open_shortcut(key: &str) -> bool {
    match key {
        SHORTCUT => open(),
        SAFE_START => crate::app::recovery::request_safe_start(Reason::Shortcut),
        _ => return false,
    }

    true
}

#[optimize(size)]
pub fn publish_shortcuts() {
    let title = tr("ASTRAL_SEARCH_EVERYWHERE");
    intents::publish_built_in(&[
        BuiltIn {
            key: SAFE_START,
            title: tr("ASTRAL_START_WITHOUT_PLUGINS"),
            subtitle: "astral",
            icon: "pause.circle",
            suggested: false,
        },
        BuiltIn {
            key: SHORTCUT,
            title,
            subtitle: "astral",
            icon: "magnifyingglass",
            suggested: true,
        },
    ]);
    keys::set_built_in(
        KeyCommand {
            id: KEY_COMMAND,
            input: "k".to_owned(),
            modifiers: keys::COMMAND | keys::SHIFT,
            title: title.to_owned(),
        },
        open,
    );
}

#[optimize(size)]
pub fn destination(key: &str) -> Option<String> {
    let route = key.strip_prefix(OPEN)?;
    crate::app::host::request(crate::app::host::Request::DismissKeyboard);

    Some(route.to_owned())
}
