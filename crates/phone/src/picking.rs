use astral_mirror::{NamedEmoji, Picker, Pickings, Shelf, Sticker};
use serde_json::{Value, json};

const SHELVES: &str = include_str!(concat!(env!("OUT_DIR"), "/shelves.txt"));
const STICKERS: &str = include_str!(concat!(env!("OUT_DIR"), "/stickers.txt"));
const FAVORITES: &str = "favorites";
const RECENT: &str = "recent";
pub const ROWS_AT_ONCE: usize = 90;
const FIRST_ROWS: usize = 24;
const PEOPLE: &str = "people";
const MAX_RECENT: usize = 27;
const GIF_WIDTH: f64 = 498.0;
const SHOWN_GIF_WIDTH: f64 = 184.5;
const GIF_HOST: &str = "https://media.tenor.com/";
const SMALL_GIF: &str = "AAAAx/";
const FULL_GIF: &str = "AAAAC/";

const CATEGORIES: [(&str, &str); 8] = [
    (PEOPLE, "People"),
    ("nature", "Nature"),
    ("food", "Food"),
    ("activity", "Activities"),
    ("travel", "Travel"),
    ("objects", "Objects"),
    ("symbols", "Symbols"),
    ("flags", "Flags"),
];

#[derive(Clone, Default)]
pub struct Picking {
    shows: Pickings,
    shelf: Option<String>,
    query: String,
    favorites: Vec<NamedEmoji>,
    recent: Vec<NamedEmoji>,
    recent_stickers: Vec<Sticker>,
    held: Option<NamedEmoji>,
    rows: usize,
    pub is_tall: bool,
}

fn shelf_of(category: &str) -> Vec<NamedEmoji> {
    SHELVES
        .lines()
        .filter_map(|line| {
            let mut words = line.splitn(3, ' ');
            (words.next()? == category).then_some(())?;

            Some(NamedEmoji {
                surrogates: words.next()?.to_owned(),
                name: words.next()?.to_owned(),
            })
        })
        .collect()
}

fn emoji_shelf(id: &str, title: &str, emoji: Vec<NamedEmoji>) -> Shelf {
    Shelf {
        id: id.to_owned(),
        title: title.to_owned(),
        emoji,
        ..Shelf::default()
    }
}

fn sticker_shelf(id: &str, title: &str, stickers: Vec<Sticker>) -> Shelf {
    Shelf {
        id: id.to_owned(),
        title: title.to_owned(),
        cover: stickers.first().cloned(),
        stickers,
        ..Shelf::default()
    }
}

fn packs() -> Vec<Shelf> {
    let mut packs: Vec<(Shelf, &str)> = Vec::new();

    for line in STICKERS.lines() {
        let mut words = line.split('\t');

        match (words.next(), words.next(), words.next(), words.next()) {
            (Some("pack"), Some(id), Some(title), Some(cover)) => {
                packs.push((sticker_shelf(id, title, Vec::new()), cover));
            }
            (Some("sticker"), Some(id), Some(name), Some(format)) => {
                if let Some((pack, _)) = packs.last_mut() {
                    pack.stickers.push(Sticker {
                        id: id.to_owned(),
                        name: name.to_owned(),
                        format_type: format.parse().unwrap_or_default(),
                    });
                }
            }
            _ => {}
        }
    }

    packs
        .into_iter()
        .map(|(mut pack, cover)| {
            pack.cover = pack
                .stickers
                .iter()
                .find(|sticker| sticker.id == cover)
                .or_else(|| pack.stickers.first())
                .cloned();
            pack
        })
        .collect()
}

pub fn standard_stickers() -> Vec<Value> {
    packs()
        .into_iter()
        .flat_map(|pack| {
            let id = pack.id;

            pack.stickers.into_iter().map(move |sticker| {
                json!({
                    "id": sticker.id,
                    "name": sticker.name,
                    "format_type": sticker.format_type,
                    "type": 1,
                    "pack_id": id,
                })
            })
        })
        .collect()
}

fn sticker_of(sticker: &Value) -> Sticker {
    serde_json::from_value(sticker.clone()).unwrap_or_default()
}

fn remember<T: PartialEq>(recent: &mut Vec<T>, used: T) {
    recent.retain(|known| *known != used);
    recent.insert(0, used);
    recent.truncate(MAX_RECENT);
}

pub fn gif_embed(picture: &str, height: f64) -> (String, Value) {
    let full = picture
        .replace(SMALL_GIF, FULL_GIF)
        .replace(".webp", ".gif");
    let height = (height * GIF_WIDTH / SHOWN_GIF_WIDTH).round() as u64;
    let drawn = json!({
        "url": full,
        "proxy_url": full,
        "width": GIF_WIDTH as u64,
        "height": height,
    });

    (
        full.clone(),
        json!({
            "type": "gifv",
            "url": full,
            "provider": { "name": "Tenor" },
            "thumbnail": drawn,
        }),
    )
}

pub fn is_gif(picture: &str) -> bool {
    picture.starts_with(GIF_HOST)
}

impl Picking {
    pub fn open(&mut self) {
        self.show(Pickings::Emoji);
        self.is_tall = false;
    }

    pub fn show(&mut self, shows: Pickings) {
        self.shows = shows;
        self.shelf = None;
        self.query.clear();
        self.held = None;
        self.rows = FIRST_ROWS;
    }

    pub fn search(&mut self, query: &str) {
        query.trim().clone_into(&mut self.query);
        self.rows = FIRST_ROWS;
    }

    pub fn choose(&mut self, shelf: &str) {
        self.query.clear();
        self.shelf = Some(shelf.to_owned());
    }

    pub fn choose_unicode(&mut self) {
        self.choose(PEOPLE);
        self.is_tall = true;
    }

    pub fn grow(&mut self) {
        self.rows += ROWS_AT_ONCE;
    }

    pub fn hold(&mut self, emoji: NamedEmoji) {
        self.held = Some(emoji);
    }

    pub fn flip_favorite(&mut self) {
        let Some(held) = self.held.take() else {
            return;
        };

        if let Some(place) = self.favorites.iter().position(|known| *known == held) {
            self.favorites.remove(place);
        } else {
            self.favorites.push(held);
        }
    }

    pub fn use_emoji(&mut self, emoji: NamedEmoji) {
        remember(&mut self.recent, emoji);
    }

    pub fn use_sticker(&mut self, sticker: &Value) {
        remember(&mut self.recent_stickers, sticker_of(sticker));
    }

    fn emoji_shelves(&self) -> Vec<Shelf> {
        let typed = self.query.to_lowercase();

        if !typed.is_empty() {
            let found = CATEGORIES
                .iter()
                .flat_map(|(id, _)| shelf_of(id))
                .filter(|emoji| emoji.name.contains(&typed))
                .collect();

            return vec![emoji_shelf("", "", found)];
        }

        [
            emoji_shelf(FAVORITES, "Favorites", self.favorites.clone()),
            emoji_shelf(RECENT, "Frequently Used", self.recent.clone()),
        ]
        .into_iter()
        .filter(|shelf| !shelf.emoji.is_empty())
        .chain(
            CATEGORIES
                .iter()
                .map(|(id, title)| emoji_shelf(id, title, shelf_of(id))),
        )
        .collect()
    }

    fn sticker_shelves(&self, servers: Vec<Shelf>) -> Vec<Shelf> {
        let recent = sticker_shelf(RECENT, "Frequently Used", self.recent_stickers.clone());
        let shelves = std::iter::once(recent)
            .chain(servers)
            .filter(|shelf| !shelf.stickers.is_empty())
            .chain(packs());
        let typed = self.query.to_lowercase();

        if typed.is_empty() {
            return shelves.collect();
        }

        let mut found: Vec<Sticker> = Vec::new();

        for sticker in shelves.flat_map(|shelf| shelf.stickers) {
            if sticker.name.to_lowercase().contains(&typed) && !found.contains(&sticker) {
                found.push(sticker);
            }
        }

        vec![sticker_shelf("", "", found)]
    }

    pub fn shown(&self, servers: &[(String, String, Vec<Value>)]) -> Picker {
        let shelves = match self.shows {
            Pickings::Emoji => self.emoji_shelves(),
            Pickings::Gifs => Vec::new(),
            Pickings::Stickers => self.sticker_shelves(
                servers
                    .iter()
                    .map(|(id, name, stickers)| {
                        sticker_shelf(id, name, stickers.iter().map(sticker_of).collect())
                    })
                    .collect(),
            ),
        };
        let shelf = self
            .shelf
            .clone()
            .or_else(|| shelves.first().map(|shelf| shelf.id.clone()))
            .unwrap_or_default();

        Picker {
            shows: self.shows,
            shelf,
            query: self.query.clone(),
            shelves,
            rows: self.rows,
            held: self.held.clone(),
            is_favorite: self
                .held
                .as_ref()
                .is_some_and(|held| self.favorites.contains(held)),
        }
    }
}
