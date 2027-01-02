use serde_json::Value;

use super::model::{Card, Page, Picture, Row, Section};

use super::pages::{
    ROW_ACTION, ROW_DANGER, ROW_INFO, ROW_LINK, STOP, action as page_action, array,
    ask_to_uninstall, catalog_package, installed_version, listing_card, market_listings, page,
    permission_description, row, section, string,
};

use crate::app::links::{copy_site_link, open_on_the_site};
use crate::plugins::listing_details::{self, Details, Release, State};
use crate::plugins::listing_texts;
use crate::plugins::marketplace;
use crate::support::host_callback::Changed;
use crate::support::translations::tr;
use crate::wire::shader;

pub const ROUTE: &str = "listing:";
pub const OPEN: &str = "open.";
const GET: &str = "get";
const WEBSITE: &str = "website";
pub(super) const COPY_LINK: &str = "copy-link";
const UNINSTALL: &str = "uninstall";
const RETRY: &str = "listing-retry";
const PLAY_ALL: &str = "play-all";

const SOUND_MOMENTS: [(&str, &str, &str); 14] = [
    ("message1", "res://ic_mana_chat", "ASTRAL_SOUND_MESSAGE"),
    (
        "call_ringing",
        "res://ic_mana_phone_call",
        "ASTRAL_SOUND_RINGING",
    ),
    ("user_join", "res://ic_mana_user_plus", "ASTRAL_SOUND_JOIN"),
    ("user_leave", "res://ic_mana_user", "ASTRAL_SOUND_LEAVE"),
    ("user_moved", "res://ic_mana_user", "ASTRAL_SOUND_MOVED"),
    ("mute", "res://ic_mana_voice_normal", "ASTRAL_SOUND_MUTE"),
    (
        "unmute",
        "res://ic_mana_voice_normal",
        "ASTRAL_SOUND_UNMUTE",
    ),
    ("deafen", "res://ic_mana_music", "ASTRAL_SOUND_DEAFEN"),
    ("undeafen", "res://ic_mana_music", "ASTRAL_SOUND_UNDEAFEN"),
    (
        "disconnect",
        "res://ic_mana_phone_call",
        "ASTRAL_SOUND_DISCONNECT",
    ),
    (
        "stream_started",
        "res://ic_mana_laptop_phone",
        "ASTRAL_SOUND_STREAM",
    ),
    (
        "stream_ended",
        "res://ic_mana_laptop_phone",
        "ASTRAL_SOUND_STREAM_ENDED",
    ),
    (
        "ptt_start",
        "res://ic_mana_voice_normal",
        "ASTRAL_SOUND_TALK",
    ),
    (
        "ptt_stop",
        "res://ic_mana_voice_normal",
        "ASTRAL_SOUND_TALK_ENDED",
    ),
];

const PLAY: &str = "play.";
const PLUGIN: &str = "plugin";
const BUNDLE: &str = "bundle";
const SAMPLE_SIDE: u32 = 48;
const PICTURE_WIDTH: u32 = 180;
const PICTURE_HEIGHT: u32 = 390;
const MAX_FROM_AUTHOR: usize = 8;
const MAX_OPTIONS: usize = 12;
const BULLET: &str = "• ";
const HEX: u32 = 16;
const RGB_DIGITS: usize = 6;
const OPAQUE: u32 = 0xFF00_0000;

fn color(hex: &str) -> Option<u32> {
    let digits = hex.strip_prefix('#')?;
    let rgb = u32::from_str_radix(digits.get(..RGB_DIGITS)?, HEX).ok()?;
    Some(OPAQUE | rgb)
}

fn picture_title(source: &str) -> String {
    let name = source.rsplit_once('.').map_or(source, |(name, _)| name);

    match name.rsplit('-').next() {
        Some("off") => tr("ASTRAL_LISTING_WITHOUT").into(),
        Some("on") => tr("ASTRAL_LISTING_WITH").into(),
        _ => String::new(),
    }
}

fn moving(details: &Details) -> Option<Picture> {
    shader::sample(details.painting.clone());

    details.painting.as_ref().map(|_| Picture {
        source: shader::SAMPLE.to_owned(),
        width: PICTURE_WIDTH,
        height: PICTURE_HEIGHT,
        ..Picture::default()
    })
}

fn part_pictures(details: &Details, listed: &[(String, Value)]) -> Vec<Picture> {
    details
        .parts
        .iter()
        .filter_map(|part| {
            let (_, package) = listed.iter().find(|(key, _)| *key == part.addon)?;

            Some(Picture {
                key: format!("{OPEN}{}", part.addon),
                source: part.picture.clone(),
                title: listing_texts::name(package),
                width: PICTURE_WIDTH,
                height: PICTURE_HEIGHT,
                ..Picture::default()
            })
        })
        .collect()
}

fn pictures(details: &Details) -> Vec<Picture> {
    let taken: Vec<Picture> = details
        .pictures
        .iter()
        .map(|source| Picture {
            source: source.clone(),
            title: picture_title(source),
            width: PICTURE_WIDTH,
            height: PICTURE_HEIGHT,
            ..Picture::default()
        })
        .chain(moving(details))
        .collect();

    if !taken.is_empty() {
        return taken;
    }

    let square = |source: &str, color: u32| Picture {
        source: source.to_owned(),
        color,
        width: SAMPLE_SIDE,
        height: SAMPLE_SIDE,
        ..Picture::default()
    };

    details
        .colors
        .iter()
        .filter_map(|hex| color(hex))
        .map(|color| square("", color))
        .chain(
            details
                .samples
                .iter()
                .map(|sample| square(&sample.source, 0)),
        )
        .collect()
}

fn text_row(key: &str, text: String) -> Row {
    row(key, "", "", ROW_INFO).subtitle(text)
}

fn release_row(release: &Release) -> Row {
    let changes = release
        .changes
        .iter()
        .map(|change| format!("{BULLET}{change}"))
        .collect::<Vec<_>>()
        .join("\n");

    row(
        &format!("release.{}", release.version),
        &format!("v{}", release.version),
        "",
        ROW_INFO,
    )
    .detail(release.date.clone())
    .subtitle(changes)
}

/// A sound's file name as words: `call_ringing` becomes `Call ringing` and `message1` becomes `Message 1`.
pub fn sound_title(name: &str) -> String {
    let mut title = String::with_capacity(name.len() + 1);

    for letter in name.chars() {
        match (title.chars().last(), letter) {
            (_, '_' | '-') => title.push(' '),
            (None, _) => title.extend(letter.to_uppercase()),
            (Some(last), _) if letter.is_ascii_digit() && last.is_alphabetic() => {
                title.push(' ');
                title.push(letter);
            }
            _ => title.push(letter),
        }
    }

    title
}

pub fn moment_place(name: &str) -> usize {
    SOUND_MOMENTS
        .iter()
        .position(|(sound, ..)| *sound == name)
        .unwrap_or(SOUND_MOMENTS.len())
}

pub fn sound_moment(name: &str) -> Option<(&'static str, &'static str)> {
    SOUND_MOMENTS
        .iter()
        .find(|(sound, ..)| *sound == name)
        .map(|(_, icon, moment)| (*icon, *moment))
}

/// Where an installed addon is switched on or set up.
pub fn installed_route(kind: &str, identifier: &str) -> String {
    match kind {
        PLUGIN => format!("plugin:{identifier}"),
        BUNDLE => format!("bundle:{identifier}"),
        _ => "design".to_owned(),
    }
}

fn detail_sections(details: &Details) -> Vec<Section> {
    let mut sections = Vec::new();

    if !details.about.is_empty() {
        sections.push(section(
            tr("ASTRAL_ABOUT"),
            vec![text_row("about", details.about.clone())],
        ));
    }

    if !details.sounds.is_empty() {
        let all = row(
            PLAY_ALL,
            tr("ASTRAL_LISTING_PLAY_ALL"),
            "res://ic_mana_music",
            ROW_ACTION,
        );
        let sounds = details.sounds.iter().enumerate().map(|(index, sound)| {
            let moment = sound_moment(&sound.name);
            let (icon, words) = moment.map_or_else(
                || ("res://ic_mana_soundboard", sound_title(&sound.name)),
                |(icon, moment)| (icon, tr(moment).to_owned()),
            );

            row(&format!("sound.{index}"), &words, icon, ROW_INFO).button(
                format!("{PLAY}{index}"),
                tr("ASTRAL_LISTING_PLAY"),
                false,
            )
        });
        sections.push(section(
            tr("ASTRAL_LISTING_SOUNDS"),
            std::iter::once(all).chain(sounds).collect(),
        ));
    }

    if !details.options.is_empty() {
        let options = details.options.iter().take(MAX_OPTIONS);
        let listed: Vec<String> = options.map(|option| format!("{BULLET}{option}")).collect();
        sections.push(section(
            tr("ASTRAL_LISTING_OPTIONS"),
            vec![text_row("options", listed.join("\n"))],
        ));
    }

    if !details.releases.is_empty() {
        sections.push(section(
            tr("ASTRAL_WHATS_NEW"),
            details.releases.iter().map(release_row).collect(),
        ));
    }

    sections
}

fn permission_section(package: &Value) -> Section {
    let mut rows: Vec<Row> = array(package, "permissions")
        .iter()
        .filter_map(Value::as_str)
        .map(|permission| {
            let (description, icon) = permission_description(permission);
            row(
                &format!("permission.{permission}"),
                &description,
                icon,
                ROW_INFO,
            )
        })
        .collect();

    if rows.is_empty() {
        rows.push(row(
            "permission.none",
            tr("ASTRAL_NO_ACCESS_TO_DISCORD_DATA"),
            "res://ic_mana_shield",
            ROW_INFO,
        ));
    }

    section(tr("ASTRAL_PERMISSIONS"), rows)
}

fn author_key(author: &Value) -> String {
    match string(author, "id") {
        id if id.is_empty() => string(author, "name"),
        id => id,
    }
}

/// The other addons on the marketplace that share an author with `package`.
pub fn by_the_same_authors(package: &Value, key: &str, listed: &[(String, Value)]) -> Vec<String> {
    let authors: Vec<String> = array(package, "authors").iter().map(author_key).collect();

    listed
        .iter()
        .filter(|(other, _)| other != key)
        .filter(|(_, other)| {
            array(other, "authors")
                .iter()
                .any(|author| authors.contains(&author_key(author)))
        })
        .map(|(other, _)| other.clone())
        .take(MAX_FROM_AUTHOR)
        .collect()
}

/// The addons linked with `key`, by their keys: what a bundle holds, or the bundles that hold an addon.
pub fn linked(package: &Value, key: &str, listed: &[(String, Value)]) -> Vec<String> {
    let holds = |bundle: &Value, part: &str| {
        array(bundle, "includes")
            .iter()
            .any(|held| held.as_str() == Some(part))
    };
    let is_bundle = key.split_once('.').is_some_and(|(kind, _)| kind == BUNDLE);

    listed
        .iter()
        .filter(|(other, listing)| {
            if is_bundle {
                holds(package, other)
            } else {
                holds(listing, key)
            }
        })
        .map(|(other, _)| other.clone())
        .collect()
}

fn listings_section(title: &str, keys: &[String], listed: &[(String, Value)]) -> Option<Section> {
    let rows: Vec<Row> = keys
        .iter()
        .filter_map(|other| {
            let (_, package) = listed.iter().find(|(key, _)| key == other)?;
            let icon = listing_card(package, other.split_once('.')?.0).icon;
            Some(
                row(
                    &format!("{OPEN}{other}"),
                    &listing_texts::name(package),
                    &icon,
                    ROW_LINK,
                )
                .subtitle(listing_texts::description(package)),
            )
        })
        .collect();

    (!rows.is_empty()).then(|| section(title, rows))
}

pub(super) fn copy_link_row() -> Row {
    row(
        COPY_LINK,
        tr("ASTRAL_COPY_LINK"),
        "res://ic_mana_link",
        ROW_ACTION,
    )
}

fn website_section() -> Section {
    let title = tr("ASTRAL_LISTING_WEBSITE");

    section(
        "",
        vec![row(WEBSITE, title, "res://ic_mana_globe_earth", ROW_LINK)],
    )
}

fn first_rows(card: &Card, kind: &str, identifier: &str) -> Vec<Row> {
    let mut rows = Vec::new();

    if !card.action_picture.is_empty() {
        rows.push(
            row(
                "status",
                tr("ASTRAL_GET"),
                "res://ic_mana_download",
                ROW_INFO,
            )
            .picture_button(&card.action_key, &card.action, &card.action_picture),
        );
    } else if card.action_primary {
        rows.push(row(GET, &card.action, "res://ic_mana_download", ROW_ACTION));
    } else {
        rows.push(row(
            "status",
            &card.action,
            "res://ic_mana_circle_check",
            ROW_INFO,
        ));
    }

    if installed_version(identifier, kind).is_some() {
        let (title, icon) = match kind {
            PLUGIN | BUNDLE => ("ASTRAL_SETTINGS", "res://ic_mana_settings"),
            _ => ("ASTRAL_DESIGN", "res://ic_mana_paint_palette"),
        };

        rows.push(row("installed", tr(title), icon, ROW_LINK));
    }

    rows.push(super::reviews_page::open_row(identifier));
    rows
}

fn details_of(key: &str, package: &Value) -> State {
    if listing_details::has_page(package) {
        listing_details::state(key, crate::settings::navigator::refresh)
    } else {
        State::Ready(Details::default())
    }
}

pub fn model(key: &str) -> Page {
    let found = key.split_once('.').and_then(|(kind, identifier)| {
        Some((kind, identifier, catalog_package(kind, identifier)?))
    });

    let Some((kind, identifier, package)) = found else {
        return page(
            tr("ASTRAL_MARKETPLACE"),
            vec![section(
                "",
                vec![text_row("missing", tr("ASTRAL_LISTING_GONE").to_owned())],
            )],
        );
    };

    if kind == PLUGIN && installed_version(identifier, kind).is_none() {
        marketplace::fetch_ahead(&package);
    }

    let card = listing_card(&package, kind);
    let mut first = first_rows(&card, kind, identifier);
    first.extend(listing_details::has_page(&package).then(copy_link_row));

    if ![PLUGIN, BUNDLE].contains(&kind) && installed_version(identifier, kind).is_some() {
        first.push(row(
            UNINSTALL,
            tr("ASTRAL_UNINSTALL"),
            "res://ic_mana_trash",
            ROW_DANGER,
        ));
    }

    let mut sections = vec![section("", first)];
    let mut shown = Vec::new();
    let listed = market_listings();
    let linked_title = if kind == BUNDLE {
        "ASTRAL_BUNDLE_PARTS"
    } else {
        "ASTRAL_LISTING_IN_BUNDLES"
    };
    sections.extend(listings_section(
        tr(linked_title),
        &linked(&package, key, &listed),
        &listed,
    ));

    match details_of(key, &package) {
        State::Ready(details) => {
            shown = pictures(&details);
            shown.extend(part_pictures(&details, &listed));
            sections.extend(detail_sections(&details));
        }
        State::Loading => sections.push(section(
            "",
            vec![text_row("loading", tr("ASTRAL_LISTING_LOADING").to_owned())],
        )),
        State::Failed => sections.push(section(
            "",
            vec![
                row(
                    RETRY,
                    tr("ASTRAL_TRY_AGAIN"),
                    "res://ic_mana_refresh",
                    ROW_ACTION,
                )
                .subtitle(tr("ASTRAL_LISTING_FAILED")),
            ],
        )),
    }

    if kind == PLUGIN {
        sections.push(permission_section(&package));
    }

    sections.extend(listings_section(
        tr("ASTRAL_LISTING_SAME_AUTHORS"),
        &by_the_same_authors(&package, key, &listed),
        &listed,
    ));
    sections.extend(listing_details::has_page(&package).then(website_section));

    let mut result = page(&listing_texts::name(&package), sections);
    result.pictures = shown;
    result.header = Some(Card {
        action: String::new(),
        opens: false,
        ..card
    });
    result
}

pub fn action(target: &str, key: &str, changed: Changed) -> Option<String> {
    let (kind, identifier) = target.split_once('.')?;

    if let Some(other) = key.strip_prefix(OPEN) {
        return Some(format!("{ROUTE}{other}"));
    }

    if key == PLAY_ALL {
        if let State::Ready(details) = listing_details::state(target, || {}) {
            listing_details::play_all(details.sounds);
        }

        return None;
    }

    if let Some(index) = key.strip_prefix(PLAY) {
        listing_details::stop_playing_all();

        if let State::Ready(details) = listing_details::state(target, || {})
            && let Some(sound) = index
                .parse::<usize>()
                .ok()
                .and_then(|index| details.sounds.get(index))
        {
            listing_details::play(&sound.source);
        }

        return None;
    }

    if key.starts_with(STOP) {
        return page_action("marketplace", key, changed);
    }

    match key {
        "installed" => Some(installed_route(kind, identifier)),
        "reviews" => Some(format!("{}{identifier}", super::reviews_page::ROUTE)),
        WEBSITE => {
            open_on_the_site(identifier);
            None
        }
        COPY_LINK => {
            copy_site_link(identifier);
            None
        }
        UNINSTALL => {
            ask_to_uninstall(&kind.replace('-', "_"), identifier);
            None
        }
        RETRY => {
            listing_details::forget(target);
            None
        }
        GET => page_action("marketplace", target, changed),
        _ => None,
    }
}
