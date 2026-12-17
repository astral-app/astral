use serde_json::Value;

use crate::compose::{Composer, all, children, id_of, named, of_kind, prop};
use crate::ink;
use crate::message::sticker_drawing;
use crate::node::{Node, Prop, node};
use crate::snapshot::{NamedEmoji, Picker, Pickings, Shelf, Sticker};
use crate::text::{emoji_uri, label};

const EMOJI: f64 = 33.0;
const EMOJI_GAP: f32 = 10.0;
const EMOJI_COLUMNS: usize = 9;
const STICKER: f64 = 64.0;
const STICKER_GAP: f32 = 14.33;
const STICKER_COLUMNS: usize = 5;
const LOADING: &str = "res://rn_ic_loading_emoji_dark";
pub const SHELF_TAB: &str = "expression-shelf-tab:";
const CATEGORY: &str = "expression.category:";
const CHOSEN_OPACITY: f64 = 1.0;
const QUIET_OPACITY: f64 = 0.5;
const CHOSEN: u32 = 0x2997_979f;
const UNFAVORITE: u32 = 0x1f97_979f;

pub fn shelf_key(id: &str) -> String {
    format!("expression-shelf:{id}")
}

fn title(shelf: &Shelf) -> Node {
    label(shelf.title.clone(), 14.0, 600, 18.0, ink::SUBTLE).set("maxLines", 1)
}

fn emoji_title(shelf: &Shelf) -> Node {
    node("view")
        .set("align", "stretch")
        .set("padding", [0.0, 8.0, 0.0, 4.0])
        .set("width", "fill")
        .set("key", shelf_key(&shelf.id))
        .with(title(shelf).set("width", "fill"))
}

fn emoji_button(emoji: &NamedEmoji, first: bool) -> Node {
    let uri = emoji_uri(&emoji.surrogates);
    let code = uri.trim_start_matches("emoji://").to_owned();
    let gap = if first { 0.0 } else { EMOJI_GAP };

    node("stack")
        .set(
            "accessibilityId",
            format!("expression.emoji:unicode:{code}"),
        )
        .set("accessibilityLabel", emoji.name.clone())
        .set("width", EMOJI)
        .set("height", EMOJI)
        .set("margin", [gap, 4.0, 0.0, 4.0])
        .set("radius", 9999.0)
        .set("pressFeedback", "none")
        .set("role", "button")
        .on(&["press", "longPress"])
        .with(
            node("image")
                .set("uri", uri)
                .set("placeholder", LOADING)
                .set("width", EMOJI)
                .set("height", EMOJI)
                .set("scale", "fit"),
        )
}

fn emoji_rows(emoji: &[NamedEmoji]) -> impl Iterator<Item = Node> + '_ {
    emoji.chunks(EMOJI_COLUMNS).map(|row| {
        node("view")
            .set("align", "stretch")
            .set("direction", "row")
            .set("width", "fill")
            .all(
                row.iter()
                    .enumerate()
                    .map(|(place, emoji)| emoji_button(emoji, place == 0)),
            )
    })
}

fn sticker_title(shelf: &Shelf) -> Node {
    node("view")
        .set("direction", "column")
        .set("width", "fill")
        .set("height", 24.0)
        .set("justify", "center")
        .set("background", ink::SHEET)
        .set("clip", true)
        .set("align", "stretch")
        .set("key", shelf_key(&shelf.id))
        .with(title(shelf))
}

fn sticker_button(sticker: &Sticker, first: bool) -> Node {
    let gap = if first { 0.0 } else { STICKER_GAP };

    node("view")
        .set("direction", "row")
        .set("margin", [gap, 0.0, 0.0, 0.0])
        .set("width", STICKER)
        .set("height", STICKER)
        .set("align", "center")
        .set("justify", "center")
        .set("role", "button")
        .set("accessibilityLabel", sticker.name.clone())
        .set(
            "accessibilityId",
            format!("expression.sticker:{}", sticker.id),
        )
        .on(&["press"])
        .with(
            sticker_drawing(sticker)
                .set("animate", false)
                .set("placeholder", LOADING)
                .set("width", STICKER)
                .set("height", STICKER)
                .set("scale", "fit"),
        )
}

fn sticker_rows(stickers: &[Sticker]) -> impl Iterator<Item = Node> + '_ {
    stickers.chunks(STICKER_COLUMNS).map(|row| {
        node("view")
            .set("direction", "row")
            .set("width", "fill")
            .set("height", 72.0)
            .set("align", "center")
            .all(
                row.iter()
                    .enumerate()
                    .map(|(place, sticker)| sticker_button(sticker, place == 0)),
            )
    })
}

fn cover_tab(shelf: &Shelf, chosen: bool) -> Node {
    let cover = shelf.cover.clone().unwrap_or_default();

    node("view")
        .set("direction", "row")
        .set("width", 40.0)
        .set("height", 40.0)
        .set("align", "center")
        .set("justify", "center")
        .set("role", "tab")
        .set("accessibilityLabel", shelf.title.clone())
        .set("accessibilitySelected", chosen)
        .set("key", format!("{SHELF_TAB}{}", shelf.id))
        .on(&["press"])
        .with(
            node("view")
                .set("direction", "row")
                .set("width", 32.0)
                .set("height", 32.0)
                .set("radius", 9999.0)
                .set("align", "center")
                .set("justify", "center")
                .set(
                    "opacity",
                    if chosen {
                        CHOSEN_OPACITY
                    } else {
                        QUIET_OPACITY
                    },
                )
                .set("background", if chosen { CHOSEN } else { 0 })
                .with(
                    sticker_drawing(&cover)
                        .set("animate", false)
                        .set("width", 24.0)
                        .set("height", 24.0)
                        .set("scale", "fit"),
                ),
        )
}

impl Picker {
    fn rows_of(&self, shelf: &Shelf) -> usize {
        usize::from(self.query.is_empty())
            + shelf.emoji.len().div_ceil(EMOJI_COLUMNS)
            + shelf.stickers.len().div_ceil(STICKER_COLUMNS)
    }

    pub fn rows_before(&self, id: &str) -> usize {
        self.shelves
            .iter()
            .take_while(|shelf| shelf.id != id)
            .map(|shelf| self.rows_of(shelf))
            .sum()
    }

    pub fn all_rows(&self) -> usize {
        self.shelves.iter().map(|shelf| self.rows_of(shelf)).sum()
    }
}

impl Composer<'_> {
    fn grid(&self) -> Option<&Value> {
        let grid = named(self.tree, "xp.grid")?;

        of_kind(grid, "list").first().copied()
    }

    fn picker_field(&mut self, query: &str) {
        let field = named(self.tree, "xp-sheet-content")
            .and_then(|sheet| of_kind(sheet, "input").first().copied());
        self.update(field, &[("value", query.into())]);
    }

    fn category_bar(&self) -> Option<&Value> {
        let bars = all(named(self.tree, "xp-sheet-content")?, &|node| {
            children(node).any(|child| {
                prop(child, "role") == "tab"
                    && prop(child, "accessibilityLabel") == "Frequently Used"
            })
        });

        bars.last().copied()
    }

    fn emoji_shelves(&mut self, picker: &Picker) {
        let Some(list) = self.grid() else {
            return;
        };
        let tree = self.tree;
        let searching = !picker.query.is_empty();
        let rows: Vec<Node> = picker
            .shelves
            .iter()
            .flat_map(|shelf| {
                (!searching)
                    .then(|| emoji_title(shelf))
                    .into_iter()
                    .chain(emoji_rows(&shelf.emoji))
            })
            .take(picker.rows)
            .collect();
        let list_id = list["id"].clone();
        let list = all(tree, &|node| node["id"] == list_id)[0];
        self.fill(list, Vec::new(), &rows);

        let Some(bar) = self.category_bar().cloned() else {
            return;
        };
        let mut kept = Vec::new();

        for tab in children(&bar) {
            let Some(shelf) = prop(tab, "accessibilityId").strip_prefix(CATEGORY) else {
                continue;
            };

            if !picker.shelves.iter().any(|known| known.id == shelf) && !searching {
                continue;
            }

            let chosen = picker.shelf == shelf;
            kept.extend(id_of(tab));
            self.update(Some(tab), &[("accessibilitySelected", chosen.into())]);
            self.update(
                children(tab).next(),
                &[
                    (
                        "opacity",
                        if chosen {
                            CHOSEN_OPACITY
                        } else {
                            QUIET_OPACITY
                        }
                        .into(),
                    ),
                    ("background", if chosen { CHOSEN } else { 0 }.into()),
                ],
            );
        }

        if let Some(id) = id_of(&bar) {
            self.writer.children(id, &kept);
        }
    }

    fn sticker_shelves(&mut self, picker: &Picker) {
        let searching = !picker.query.is_empty();
        let rows: Vec<Node> = picker
            .shelves
            .iter()
            .flat_map(|shelf| {
                (!searching)
                    .then(|| sticker_title(shelf))
                    .into_iter()
                    .chain(sticker_rows(&shelf.stickers))
            })
            .take(picker.rows)
            .collect();

        if let Some(list) = self.grid().cloned() {
            self.fill(&list, Vec::new(), &rows);
            self.drop_pinned_letters(&list);
        }

        let tabs: Vec<Node> = picker
            .shelves
            .iter()
            .map(|shelf| cover_tab(shelf, shelf.id == picker.shelf))
            .collect();
        let bar = self.category_bar().cloned();
        self.replace(bar.as_ref(), &tabs);
    }

    pub fn emoji_details(&mut self) {
        let Some(held) = self
            .view
            .picker
            .as_ref()
            .and_then(|picker| picker.held.as_ref())
        else {
            return;
        };
        let favorite = self
            .view
            .picker
            .as_ref()
            .is_some_and(|picker| picker.is_favorite);
        let sheets = of_kind(self.tree, "sheet");
        let Some(sheet) = sheets
            .into_iter()
            .rfind(|sheet| named(sheet, "emoji-favorite").is_some())
            .cloned()
        else {
            return;
        };
        let texts = of_kind(&sheet, "text");
        let name = format!(":{}:", held.name);
        self.update(
            texts.first().copied(),
            &[("text", held.surrogates.clone().into())],
        );
        self.update(texts.get(1).copied(), &[("text", name.into())]);

        let (words, fill, color) = if favorite {
            ("Unfavorite Emoji", UNFAVORITE, ink::PRIMARY)
        } else {
            ("Favorite Emoji", ink::BLURPLE, ink::WHITE)
        };
        let button = named(&sheet, "emoji-favorite");
        self.update(
            button,
            &[
                ("accessibilityLabel", words.into()),
                ("background", fill.into()),
            ],
        );
        self.update(
            button.and_then(|button| of_kind(button, "text").first().copied()),
            &[("text", words.into()), ("color", Prop::from(color))],
        );
    }

    pub fn picker(&mut self) {
        let Some(picker) = self.view.picker.as_ref() else {
            return;
        };

        self.picker_field(&picker.query);

        match picker.shows {
            Pickings::Emoji => self.emoji_shelves(picker),
            Pickings::Stickers => self.sticker_shelves(picker),
            Pickings::Gifs => {}
        }

        self.emoji_details();
    }
}
