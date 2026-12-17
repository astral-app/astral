use crate::clock::sent_at;
use crate::ink;
use crate::member_list;
use crate::message::{avatar_uri, name_color, picture};
use crate::node::{Node, Prop, node};
use crate::server::channel_icon;
use crate::snapshot::{Channel, File, Message, Person, Search, Snapshot};
use crate::text::{Writing, label};
use crate::threads;
use std::collections::BTreeMap;

const HAS: &str = "has:";
const FROM: &str = "from:";
const PICKED: u32 = 0xff79_8df9;
const TILE_SIDE: f64 = 117.0;
const CARD_WIDTH: f64 = 176.5;
const LINK_HEIGHT: f64 = 125.64;
const TILES_IN_A_ROW: usize = 3;
const LINKS_IN_A_ROW: usize = 2;
const RESULT_LINES: i32 = 4;
const PINNED_LINES: i32 = 10;
const NOTHING: &str = "We searched far and wide. Unfortunately, no results were found.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Messages,
    Members,
    Media,
    Pins,
    Threads,
    Links,
    Files,
}

const EVERY_TAB: [Tab; 6] = [
    Tab::Members,
    Tab::Media,
    Tab::Pins,
    Tab::Threads,
    Tab::Links,
    Tab::Files,
];

impl Tab {
    fn name(self) -> &'static str {
        match self {
            Tab::Messages => "Messages",
            Tab::Members => "Members",
            Tab::Media => "Media",
            Tab::Pins => "Pins",
            Tab::Threads => "Threads",
            Tab::Links => "Links",
            Tab::Files => "Files",
        }
    }

    fn holds(self, message: &Message) -> bool {
        match self {
            Tab::Messages => true,
            Tab::Media => pictures(message).next().is_some(),
            Tab::Pins => message.pinned,
            Tab::Links => link(message).is_some(),
            Tab::Files => !message.files.is_empty(),
            Tab::Members | Tab::Threads => false,
        }
    }
}

fn pictures(message: &Message) -> impl Iterator<Item = &str> {
    let embedded = message
        .embeds
        .iter()
        .filter(|embed| embed.is_media())
        .filter_map(|embed| embed.thumbnail.as_ref());

    message
        .images
        .iter()
        .chain(embedded)
        .map(|picture| picture.url.as_str())
}

fn link(message: &Message) -> Option<&str> {
    message
        .content
        .split_whitespace()
        .map(|word| word.trim_matches(['<', '>', '(', ')']))
        .find(|word| word.starts_with("https://") || word.starts_with("http://"))
}

fn filters_and_words(query: &str) -> (Vec<String>, String) {
    let query = query.to_lowercase();
    let (filters, words): (Vec<&str>, Vec<&str>) = query
        .split_whitespace()
        .partition(|word| word.starts_with(HAS) || word.starts_with(FROM));

    (
        filters.iter().map(|filter| (*filter).to_owned()).collect(),
        words.join(" "),
    )
}

fn wrote(snapshot: &Snapshot, message: &Message, name: &str) -> bool {
    let person = snapshot.person(&message.author);

    person.username.to_lowercase().starts_with(name) || person.name.to_lowercase().starts_with(name)
}

fn passes(snapshot: &Snapshot, message: &Message, filter: &str) -> bool {
    if let Some(name) = filter.strip_prefix(FROM) {
        return wrote(snapshot, message, name);
    }

    match filter.strip_prefix(HAS).unwrap_or_default() {
        "image" => {
            !message.images.is_empty()
                || message.embeds.iter().any(|embed| embed.thumbnail.is_some())
        }
        "video" => message.embeds.iter().any(|embed| embed.video.is_some()),
        "link" => link(message).is_some(),
        "file" => !message.files.is_empty(),
        "embed" => !message.embeds.is_empty(),
        "sticker" => !message.stickers.is_empty(),
        "forward" => message.forwarded,
        _ => false,
    }
}

fn found<'a>(snapshot: &'a Snapshot, channel: &str, query: &str) -> Vec<&'a Message> {
    let (filters, query) = filters_and_words(query);

    snapshot
        .messages
        .get(channel)
        .into_iter()
        .flatten()
        .rev()
        .filter(|message| !message.joined && message.notice.is_none())
        .filter(|message| {
            filters
                .iter()
                .all(|filter| passes(snapshot, message, filter))
        })
        .filter(|message| query.is_empty() || message.content.to_lowercase().contains(&query))
        .collect()
}

pub fn tabs(snapshot: &Snapshot, channel: &str, query: &str) -> Vec<(Tab, usize)> {
    if query.trim().is_empty() {
        return EVERY_TAB.map(|tab| (tab, 0)).to_vec();
    }

    let messages = found(snapshot, channel, query);

    [Tab::Messages, Tab::Media, Tab::Links, Tab::Files]
        .into_iter()
        .map(|tab| {
            let count = messages.iter().filter(|message| tab.holds(message)).count();
            (tab, count)
        })
        .filter(|(tab, count)| *tab == Tab::Messages || *count > 0)
        .collect()
}

pub fn tab_row(shown: &[(Tab, usize)], picked: usize, counted: bool) -> Vec<Node> {
    shown
        .iter()
        .enumerate()
        .map(|(place, (tab, count))| tab_button(*tab, counted.then_some(*count), place == picked))
        .collect()
}

fn tab_button(tab: Tab, count: Option<usize>, picked: bool) -> Node {
    let color = if picked { PICKED } else { ink::MUTED };
    let spoken = count.map_or_else(
        || tab.name().to_owned(),
        |count| format!("{}, ({count})", tab.name()),
    );
    let underline = node("stack")
        .set("absolute", true)
        .set("paddingBox", true)
        .set("gravity", "bottom|start")
        .set("width", "fill")
        .set("height", 2.0)
        .set("background", PICKED)
        .set("radiusTopLeft", 4.0)
        .set("radiusTopRight", 4.0)
        .set("accessibilityHidden", true);

    node("view")
        .set("direction", "row")
        .set("padding", [0.0, 0.0, 0.0, 14.0])
        .set("justify", "center")
        .set("pressFeedback", "none")
        .set("align", "stretch")
        .set("role", "tab")
        .set("accessibilityLabel", spoken)
        .set("accessibilitySelected", picked)
        .on(&["pressIn", "pressOut", "press"])
        .with(label(tab.name(), 14.0, 600, 18.0, color))
        .maybe(count.map(|count| {
            node("view")
                .set("margin", [8.0, 0.0, 0.0, 0.0])
                .set("align", "stretch")
                .with(label(format!("({count})"), 14.0, 500, 18.0, color))
        }))
        .maybe(picked.then_some(underline))
}

struct Page<'a> {
    writing: &'a Writing<'a>,
    channel: &'a Channel,
}

fn place_icon(channel: &Channel) -> Node {
    node("image")
        .set("uri", format!("res://{}", channel_icon(channel)))
        .set("width", 16.0)
        .set("height", 16.0)
        .set("tint", ink::SUBTLE)
}

impl Page<'_> {
    fn header(&self) -> Node {
        node("view")
            .set("direction", "row")
            .set("margin", [0.0, 0.0, 16.0, 12.0])
            .set("align", "center")
            .with(
                node("view")
                    .set("margin", [0.0, 0.0, 5.0, 0.0])
                    .set("align", "stretch")
                    .with(place_icon(self.channel)),
            )
            .with(label(
                self.channel.name.clone(),
                14.0,
                600,
                18.0,
                ink::SUBTLE,
            ))
    }

    fn result(&self, message: &Message, lines: i32) -> Node {
        let person = self.writing.person(&message.author);
        let (short, long) = self.writing.clock.ago(sent_at(&message.id));
        let title = node("view")
            .set("direction", "row")
            .set("margin", [0.0, 0.0, 0.0, 2.0])
            .set("width", "fill")
            .set("align", "center")
            .with(
                node("view")
                    .set("direction", "row")
                    .set("minWidth", 0.0)
                    .set("shrink", true)
                    .set("align", "center")
                    .with(
                        label(person.name.clone(), 14.0, 600, 18.0, name_color(&person))
                            .set("shrink", true),
                    ),
            )
            .with(
                label(short, 12.0, 500, 16.0, ink::NORMAL)
                    .set("margin", [8.0, 0.0, 0.0, 0.0])
                    .set("accessibilityLabel", long.clone()),
            );
        let said = self.said(message, lines);
        let body = node("view")
            .set("direction", "column")
            .set("flex", 1.0)
            .set("align", "start")
            .set("justify", "center")
            .with(title)
            .with(
                node("view")
                    .set("direction", "column")
                    .set("padding", [0.0, 0.0, 16.0, 14.0])
                    .set("width", "fill")
                    .set("align", "start")
                    .set("accessibilityId", "message-row-chat-item")
                    .all(said),
            );
        let row = node("view")
            .set("direction", "row")
            .set("width", "fill")
            .set("align", "start")
            .with(
                node("view")
                    .set("margin", [0.0, 0.0, 12.0, 0.0])
                    .set("align", "stretch")
                    .with(face(&person)),
            )
            .with(body);

        node("view")
            .set("width", "fill")
            .set("align", "stretch")
            .set("role", "button")
            .set(
                "accessibilityLabel",
                format!(
                    "{}, {}, {long}, {}",
                    self.channel.name,
                    person.name,
                    self.writing.plain(&message.content)
                ),
            )
            .set("accessibilityId", format!("search.result:{}", message.id))
            .with(
                node("stack")
                    .set("width", "fill")
                    .set("pressFeedback", "none")
                    .set("pressDelay", 130)
                    .with(
                        node("view")
                            .set("direction", "column")
                            .set("width", "fill")
                            .set("padding", [16.0, 8.0, 16.0, 8.0])
                            .set("align", "start")
                            .with(self.header())
                            .with(row),
                    ),
            )
    }

    fn said(&self, message: &Message, lines: i32) -> Vec<Node> {
        if message.content.is_empty() {
            let name = message
                .files
                .first()
                .map_or_else(|| "Tap to see message".to_owned(), |file| file.name.clone());

            return vec![label(name, 16.0, 400, 20.0, ink::SUBTLE)];
        }

        self.writing
            .message(message)
            .into_iter()
            .map(|block| block.set("maxLines", lines))
            .collect()
    }

    fn results(&self, messages: &[&Message], lines: i32) -> Node {
        let gap = || {
            node("view")
                .set("width", "fill")
                .set("align", "stretch")
                .set("pressable", false)
                .with(node("view").set("width", "fill").set("height", 4.0))
        };
        let rows = messages
            .iter()
            .flat_map(|message| [self.result(message, lines), gap()])
            .collect();

        list([0.0, 8.0, 0.0, 50.0], rows)
    }

    fn media(&self, messages: &[&Message]) -> Node {
        let shown: Vec<(&str, Person)> = messages
            .iter()
            .flat_map(|message| {
                pictures(message).map(|url| (url, self.writing.person(&message.author)))
            })
            .collect();
        let rows = shown
            .chunks(TILES_IN_A_ROW)
            .map(|tiles| {
                node("view")
                    .set("direction", "row")
                    .set("padding", [16.0, 0.0, 16.0, 4.0])
                    .set("width", "fill")
                    .set("gap", 4.0)
                    .set("align", "stretch")
                    .all(tiles.iter().map(|(url, person)| tile(url, person)))
            })
            .collect();

        list([0.0, 16.0, 0.0, 50.0], rows)
    }

    fn links(&self, messages: &[&Message]) -> Node {
        cards(
            messages
                .iter()
                .map(|message| self.link_card(message))
                .collect(),
        )
    }

    fn files(&self, messages: &[&Message]) -> Node {
        cards(
            messages
                .iter()
                .flat_map(|message| {
                    message
                        .files
                        .iter()
                        .map(|file| self.file_card(message, file))
                })
                .collect(),
        )
    }

    fn link_card(&self, message: &Message) -> Node {
        let url = link(message).unwrap_or_default();
        let embed = message.embeds.first();
        let title = embed
            .and_then(|embed| embed.title.as_deref())
            .unwrap_or(url);
        let shown = embed
            .and_then(|embed| embed.thumbnail.as_ref().or(embed.image.as_ref()))
            .map(|thumbnail| {
                picture(&thumbnail.url, CARD_WIDTH, LINK_HEIGHT, 0.0).set("scale", "crop")
            });

        self.card(
            message,
            shown.unwrap_or_else(|| card_icon("res://ic_mana_link")),
            title,
            label(url, 12.0, 500, 16.0, ink::LINK).set("minWidth", 0.0),
        )
    }

    fn file_card(&self, message: &Message, file: &File) -> Node {
        self.card(
            message,
            card_icon("res://ic_mana_file"),
            &file.name,
            label(size_of(file.bytes), 12.0, 500, 16.0, ink::MUTED),
        )
    }

    fn card(&self, message: &Message, shown: Node, title: &str, about: Node) -> Node {
        let top = node("view")
            .set("direction", "column")
            .set("width", "fill")
            .set("background", ink::LINE)
            .set("clip", true)
            .set("align", "stretch")
            .with(
                node("view")
                    .set("direction", "row")
                    .set("width", "fill")
                    .set("height", LINK_HEIGHT)
                    .set("align", "center")
                    .set("justify", "center")
                    .set("clip", true)
                    .with(shown),
            );
        let words = node("view")
            .set("direction", "column")
            .set("padding", [12.0, 12.0, 12.0, 4.0])
            .set("gap", 4.0)
            .set("align", "start")
            .with(label(title, 16.0, 600, 20.0, ink::PRIMARY).set("minWidth", 0.0))
            .with(about);
        let person = self.writing.person(&message.author);
        let line = |icon: Node, text: String, color: u32| {
            node("view")
                .set("direction", "row")
                .set("gap", 4.0)
                .set("align", "center")
                .with(icon)
                .with(
                    label(text, 12.0, 500, 16.0, color)
                        .set("minWidth", 0.0)
                        .set("shrink", true),
                )
        };
        let origin = node("view")
            .set("direction", "column")
            .set("padding", [12.0, 4.0, 12.0, 12.0])
            .set("width", "fill")
            .set("gap", 4.0)
            .set("align", "start")
            .with(line(
                picture(avatar_uri(&person), 16.0, 16.0, 9999.0),
                person.name.clone(),
                ink::SUBTLE,
            ))
            .with(line(
                place_icon(self.channel).set("tint", ink::MUTED),
                self.channel.name.clone(),
                ink::MUTED,
            ));

        node("view")
            .set("direction", "column")
            .set("padding", [1.0, 1.0, 1.0, 1.0])
            .set("width", CARD_WIDTH)
            .set("align", "start")
            .set("background", ink::TILE_FAINT)
            .set("radius", 12.0)
            .set("borderColor", ink::LINE)
            .set("borderWidth", 1.0)
            .set("clip", true)
            .set("pressFeedback", "none")
            .set("pressDelay", 130)
            .set("role", "button")
            .set("accessibilityId", format!("search.result:{}", message.id))
            .set("accessibilityLabel", title)
            .on(&["press"])
            .with(top)
            .with(words)
            .with(origin)
    }
}

fn card_icon(uri: &str) -> Node {
    node("image")
        .set("uri", uri)
        .set("width", 32.0)
        .set("height", 32.0)
        .set("tint", ink::MUTED)
}

fn size_of(bytes: u64) -> String {
    const UNIT: f64 = 1024.0;

    if bytes < 1024 {
        return format!("{bytes} bytes");
    }

    let mut size = bytes as f64 / UNIT;

    for unit in ["KB", "MB"] {
        if size < UNIT {
            return format!("{size:.2} {unit}");
        }

        size /= UNIT;
    }

    format!("{size:.2} GB")
}

fn cards(shown: Vec<Node>) -> Node {
    if shown.is_empty() {
        return nothing();
    }

    let mut rows: Vec<Vec<Node>> = Vec::new();

    for card in shown {
        match rows.last_mut() {
            Some(row) if row.len() < LINKS_IN_A_ROW => row.push(card),
            _ => rows.push(vec![card]),
        }
    }

    let block = node("view")
        .set("direction", "column")
        .set("padding", [16.0, 16.0, 16.0, 0.0])
        .set("width", "fill")
        .set("gap", 8.0)
        .set("align", "stretch")
        .all(rows.into_iter().map(|row| {
            node("view")
                .set("direction", "row")
                .set("gap", 8.0)
                .set("align", "stretch")
                .all(row)
        }));

    list([0.0, 0.0, 0.0, 50.0], vec![block])
}

fn face(person: &Person) -> Node {
    let decoration = person.decoration.as_deref().map(|worn| {
        picture(worn, 58.0, 58.0, 0.0)
            .set("absolute", true)
            .set("paddingBox", true)
            .set("scale", "fit")
    });

    node("stack")
        .set("margin", [-5.0, -5.0, -5.0, -5.0])
        .set("width", 58.0)
        .set("height", 58.0)
        .with(
            picture(avatar_uri(person), 48.0, 48.0, 9999.0)
                .set("absolute", true)
                .set("paddingBox", true)
                .set("gravity", "top|start")
                .set("margin", [5.0, 5.0, 0.0, 0.0]),
        )
        .maybe(decoration)
}

fn tile(url: &str, person: &Person) -> Node {
    let poster = node("view")
        .set("direction", "column")
        .set("padding", [1.0, 1.0, 1.0, 1.0])
        .set("absolute", true)
        .set("paddingBox", true)
        .set("gravity", "top|end")
        .set("margin", [0.0, 8.0, 8.0, 0.0])
        .set("background", ink::TILE_FAINT)
        .set("radius", 9999.0)
        .with(picture(avatar_uri(person), 24.0, 24.0, 9999.0));

    node("stack")
        .set("width", TILE_SIDE)
        .set("height", TILE_SIDE)
        .set("background", ink::LINE)
        .set("radius", 4.0)
        .set("clip", true)
        .with(picture(url, TILE_SIDE, TILE_SIDE, 0.0))
        .with(poster)
}

fn list(padding: [f32; 4], rows: Vec<Node>) -> Node {
    if rows.is_empty() {
        return nothing();
    }

    node("list")
        .set("padding", padding)
        .set("width", "fill")
        .set("flex", 1.0)
        .set("keyboardDismiss", "onDrag")
        .set("count", i32::try_from(rows.len()).unwrap_or_default())
        .set("first", 0)
        .set("noCollection", true)
        .all(rows)
}

fn nothing() -> Node {
    node("view")
        .set("direction", "row")
        .set("padding", [0.0, 0.0, 0.0, 34.0])
        .set("width", "fill")
        .set("flex", 1.0)
        .set("align", "center")
        .set("justify", "center")
        .with(
            label(NOTHING, 14.0, 500, 18.0, ink::MUTED)
                .set("maxLines", Prop::Unset)
                .set("textAlign", "center")
                .set("width", "75%"),
        )
}

fn no_threads() -> Node {
    let wrapped = |text: &str, size: f64, weight: i32, line: f64, color: u32, top: f32| {
        label(text, size, weight, line, color)
            .set("maxLines", Prop::Unset)
            .set("textAlign", "center")
            .set("margin", [16.0, top, 16.0, 0.0])
    };

    node("view")
        .set("direction", "column")
        .set("width", "fill")
        .set("flex", 1.0)
        .set("align", "center")
        .set("justify", "center")
        .with(
            node("view")
                .set("direction", "row")
                .set("padding", [12.0, 12.0, 12.0, 12.0])
                .set("background", ink::LINE)
                .set("radius", 9999.0)
                .with(
                    node("image")
                        .set("uri", "res://ic_mana_thread_plus")
                        .set("width", 24.0)
                        .set("height", 24.0)
                        .set("tint", ink::SUBTLE),
                ),
        )
        .with(wrapped(
            "There are no threads.",
            20.0,
            600,
            24.0,
            ink::PRIMARY,
            16.0,
        ))
        .with(wrapped(
            "Stay focused on a conversation with a thread - a temporary text channel.",
            14.0,
            500,
            18.0,
            ink::NORMAL,
            4.0,
        ))
}

fn shown_page(page: &Page, tab: Tab, messages: &[&Message], members: Vec<Node>) -> Node {
    let held: Vec<&Message> = messages
        .iter()
        .copied()
        .filter(|message| tab.holds(message))
        .collect();
    let shown = match tab {
        Tab::Members => list([0.0, 0.0, 0.0, 34.0], members),
        Tab::Threads => threads::page(page.writing, page.channel).unwrap_or_else(no_threads),
        Tab::Media => page.media(&held),
        Tab::Links => page.links(&held),
        Tab::Pins => page.results(&held, PINNED_LINES),
        Tab::Messages => page.results(&held, RESULT_LINES),
        Tab::Files => page.files(&held),
    };

    node("view")
        .set("direction", "column")
        .set("height", "fill")
        .set("align", "start")
        .with(shown)
}

pub fn pages(
    writing: &Writing,
    channel: &Channel,
    search: &Search,
    people: &BTreeMap<String, Person>,
) -> Vec<Node> {
    let page = Page { writing, channel };
    let messages = found(writing.snapshot, &channel.id, &search.query);

    tabs(writing.snapshot, &channel.id, &search.query)
        .into_iter()
        .map(|(tab, _)| {
            let members = member_list::rows(people).into_iter().skip(1).collect();

            shown_page(&page, tab, &messages, members)
        })
        .collect()
}

pub fn details(
    writing: &Writing,
    channel: &Channel,
    name: &str,
    people: &BTreeMap<String, Person>,
) -> Option<Node> {
    let tab = EVERY_TAB.into_iter().find(|tab| tab.name() == name)?;
    let page = Page { writing, channel };
    let messages = found(writing.snapshot, &channel.id, "");

    Some(shown_page(&page, tab, &messages, member_list::rows(people)))
}
