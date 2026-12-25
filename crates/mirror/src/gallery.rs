use crate::ink;

use crate::message::{
    IMAGE_HEIGHT, IMAGE_RADIUS, MEDIA_WIDTH, alt_badge, fitted, framed, picture, play_button,
    sized, still,
};

use crate::node::{Node, node};
use crate::snapshot::{MediaItem, Message, Picture};
use crate::text::{Writing, label};
use crate::viewer::OPEN;

pub const SPOILER: &str = "media.spoiler:";
const GAP: f64 = 4.0;
const INNER_RADIUS: f64 = 2.0;
const IN_A_ROW: usize = 3;
const BLUR: f64 = 24.0;
const BIG_PLAY: f64 = 64.0;
const SMALL_PLAY: f64 = 40.0;
const ALL_ROUND: f64 = 9999.0;

struct Shown<'a> {
    key: String,
    picture: &'a Picture,
    is_video: bool,
    is_covered: bool,
}

/// How wide a gallery is, and with it each of its tiles.
#[derive(Clone, Copy)]
struct Grid {
    width: f64,
}

impl Grid {
    fn half(self) -> f64 {
        (self.width - GAP) / 2.0
    }

    fn third(self) -> f64 {
        (self.width - 2.0 * GAP) / 3.0
    }

    fn tall(self) -> f64 {
        2.0 * self.third() + GAP
    }
}

#[derive(Clone, Copy)]
struct Tile {
    width: f64,
    height: f64,
}

fn all_shown<'a>(
    message: &str,
    first: usize,
    items: impl Iterator<Item = (&'a Picture, bool)>,
    writing: &Writing,
) -> Vec<Shown<'a>> {
    items
        .enumerate()
        .map(|(place, (picture, is_video))| {
            let key = format!("{message}:{}", first + place);

            Shown {
                is_covered: picture.spoiler && !writing.revealed.contains(&key),
                key,
                picture,
                is_video,
            }
        })
        .collect()
}

fn covering(picture: &Picture, tile: Tile) -> Tile {
    let (width, height) = (f64::from(picture.width), f64::from(picture.height));

    if width <= 0.0 || height <= 0.0 {
        return tile;
    }

    let scale = (tile.width / width).max(tile.height / height);

    Tile {
        width: (width * scale).round(),
        height: (height * scale).round(),
    }
}

pub fn spoiler_cover() -> Node {
    node("view")
        .set("direction", "row")
        .set("absolute", true)
        .set("width", "fill")
        .set("height", "fill")
        .set("align", "center")
        .set("justify", "center")
        .with(
            node("view")
                .set("padding", [12.0, 8.0, 12.0, 8.0])
                .set("background", ink::SHADE)
                .set("radius", ALL_ROUND)
                .with(label("SPOILER", 14.0, 700, 18.0, ink::WHITE)),
        )
}

fn framed_picture(shown: &Shown<'_>, tile: Tile, source: Tile, radius: f64, play: f64) -> Node {
    let picture_shown = if shown.is_video {
        still(shown.picture)
    } else {
        shown.picture.clone()
    };

    let drawn = picture(
        &sized(&picture_shown.url, source.width, source.height),
        tile.width,
        tile.height,
        radius,
    );
    let frame = framed(tile.width, tile.height, radius);

    if shown.is_covered {
        return frame
            .set("accessibilityLabel", "Spoiler")
            .set("accessibilityId", format!("{SPOILER}{}", shown.key))
            .with(drawn.set("contentBlur", BLUR))
            .with(spoiler_cover());
    }

    frame
        .set(
            "accessibilityLabel",
            if shown.is_video { "Video" } else { "Image" },
        )
        .set("accessibilityId", format!("{OPEN}{}", shown.key))
        .with(drawn)
        .maybe(shown.is_video.then(|| play_button(play)))
        .maybe((shown.picture.described && !shown.is_video).then(alt_badge))
}

fn alone(shown: &Shown<'_>, grid: Grid) -> Node {
    let (width, height) = fitted(shown.picture, grid.width, IMAGE_HEIGHT);
    let tile = Tile { width, height };

    framed_picture(shown, tile, tile, IMAGE_RADIUS, BIG_PLAY)
}

fn tiled(shown: &Shown<'_>, width: f64, height: f64) -> Node {
    let tile = Tile { width, height };

    framed_picture(
        shown,
        tile,
        covering(shown.picture, tile),
        INNER_RADIUS,
        SMALL_PLAY,
    )
}

fn row(tiles: impl IntoIterator<Item = Node>) -> Node {
    node("view")
        .set("direction", "row")
        .set("gap", GAP)
        .set("align", "start")
        .all(tiles)
}

fn even_row(shown: &[Shown<'_>], width: f64, height: f64) -> Node {
    row(shown.iter().map(|one| tiled(one, width, height)))
}

fn lead_row(shown: &[Shown<'_>], grid: Grid) -> Node {
    if shown.len() == 1 {
        even_row(shown, grid.width, grid.tall())
    } else {
        even_row(shown, grid.half(), grid.tall())
    }
}

fn beside_two(shown: &[Shown<'_>], grid: Grid) -> Node {
    let (tall, third) = (grid.tall(), grid.third());
    let side = node("view")
        .set("direction", "column")
        .set("gap", GAP)
        .set("align", "start")
        .all(shown[1..].iter().map(|one| tiled(one, third, third)));

    row([tiled(&shown[0], tall, tall), side])
}

fn rows(shown: &[Shown<'_>], grid: Grid) -> Vec<Node> {
    let third = grid.third();

    match shown.len() {
        2 => vec![lead_row(shown, grid)],
        3 => vec![beside_two(shown, grid)],
        4 => shown
            .chunks(2)
            .map(|pair| even_row(pair, grid.half(), third))
            .collect(),
        count => {
            let (lead, rest) = shown.split_at(count % IN_A_ROW);

            (!lead.is_empty())
                .then(|| lead_row(lead, grid))
                .into_iter()
                .chain(
                    rest.chunks(IN_A_ROW)
                        .map(|three| even_row(three, third, third)),
                )
                .collect()
        }
    }
}

pub fn gallery(message: &Message, writing: &Writing) -> Option<Node> {
    let images = message.images.iter().map(|picture| (picture, false));
    let videos = message.videos.iter().map(|picture| (picture, true));

    arranged(
        &all_shown(&message.id, 0, images.chain(videos), writing),
        Grid { width: MEDIA_WIDTH },
    )
}

/// A gallery a bot put into its message, whose first picture is the message's `first`.
pub fn of_items(
    message: &str,
    first: usize,
    items: &[MediaItem],
    width: f64,
    writing: &Writing,
) -> Node {
    let items = items.iter().map(|item| (&item.picture, item.is_video));

    arranged(&all_shown(message, first, items, writing), Grid { width })
        .unwrap_or_else(|| node("view"))
}

fn arranged(shown: &[Shown<'_>], grid: Grid) -> Option<Node> {
    match shown {
        [] => None,
        [only] => Some(alone(only, grid)),
        several => Some(
            node("view")
                .set("direction", "column")
                .set("gap", GAP)
                .set("align", "start")
                .set("width", grid.width)
                .set("radius", IMAGE_RADIUS)
                .set("clip", true)
                .all(rows(several, grid)),
        ),
    }
}
