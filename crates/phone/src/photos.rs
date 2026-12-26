use std::sync::LazyLock;
use std::time::Duration;

use astral_core::app::{picked_media, platform};
use astral_core::support::executor;
use astral_mirror::{Choice, MediaTile};
use serde::Deserialize;
use serde_json::{Value, json};

pub const TILE: &str = "media-tile-";
const PICKED: &str = "picked://p";
const TITLE: &str = "Photos";

/// The few photos and videos on the simulated phone, one for each way loading a video goes.
#[derive(Deserialize)]
struct Library {
    file: Vec<Photo>,
}

#[derive(Deserialize)]
struct Photo {
    name: String,
    title: String,
    mime: String,
    bytes: u64,
    width: u32,
    height: u32,
    #[serde(default)]
    seconds: f64,
    #[serde(default)]
    load_ms: u64,
    #[serde(default)]
    cloud: bool,
}

static LIBRARY: LazyLock<Vec<Photo>> = LazyLock::new(|| {
    toml::from_str::<Library>(include_str!("photos.toml"))
        .map(|library| library.file)
        .unwrap_or_default()
});

impl Photo {
    fn is_video(&self) -> bool {
        self.mime.starts_with("video")
    }
}

fn source(place: usize) -> String {
    format!("studio-photo-{place}")
}

/// What the phone's photo library answers when astral asks for the newest files.
pub fn entries(limit: u64) -> String {
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    let entries: Vec<Value> = LIBRARY
        .iter()
        .take(limit)
        .enumerate()
        .map(|(place, photo)| {
            json!({
                "size": photo.bytes,
                "duration": photo.seconds,
                "type": if photo.is_video() { "video" } else { "image" },
                "source": source(place),
                "width": photo.width,
                "height": photo.height,
            })
        })
        .collect();

    Value::from(entries).to_string()
}

/// Tells astral which files Discord's picker lists, as the phone's own picker does when it opens.
pub fn list() {
    let files: Vec<Value> = LIBRARY
        .iter()
        .enumerate()
        .map(|(place, photo)| {
            json!({
                "handle": format!("{PICKED}{}", place + 1),
                "asset": source(place),
                "mime": photo.mime,
                "size": photo.bytes,
                "duration_ms": photo.seconds * 1000.0,
                "width": photo.width,
                "height": photo.height,
            })
        })
        .collect();
    picked_media::listed(&json!({ "files": files }));
}

/// Loads a video for astral. One that is still in iCloud takes a while, and fails without a connection.
pub fn find(url: &str, wanted: &str, online: bool) {
    let found = LIBRARY
        .iter()
        .enumerate()
        .find(|(place, _)| source(*place) == wanted)
        .map(|(_, photo)| photo);
    let file = found
        .filter(|photo| online || !photo.cloud)
        .map(|photo| photo.name.clone());
    let delay = Duration::from_millis(found.map_or(0, |photo| photo.load_ms));
    let url = url.to_owned();
    executor::after(delay, move || {
        platform::picked_video_found(&url, file.as_deref());
    });
}

/// What the photo sheet shows: every file, or the picked one before it is sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Photos {
    All,
    Picked(String),
}

fn tiles() -> Vec<MediaTile> {
    LIBRARY
        .iter()
        .enumerate()
        .map(|(place, photo)| MediaTile {
            id: format!("{TILE}{}", place + 1),
            uri: format!("{PICKED}{}", place + 1),
            name: photo.title.clone(),
            seconds: photo.seconds as u32,
        })
        .collect()
}

impl Photos {
    pub fn choice(&self) -> Choice {
        let tiles = tiles();

        match self {
            Photos::All => Choice {
                title: TITLE.to_owned(),
                media: tiles,
                ..Choice::default()
            },
            Photos::Picked(picked) => {
                let preview = tiles.into_iter().find(|tile| tile.id == *picked);

                Choice {
                    title: preview
                        .as_ref()
                        .map(|tile| tile.name.clone())
                        .unwrap_or_default(),
                    preview,
                    ..Choice::default()
                }
            }
        }
    }
}

/// The attachment a message carries for a tile of the picker.
pub fn attachment(tile: &str) -> Option<Value> {
    let place = tile.strip_prefix(TILE)?.parse::<usize>().ok()?;
    let photo = LIBRARY.get(place.checked_sub(1)?)?;

    Some(json!({
        "id": "0",
        "filename": photo.name,
        "uploaded_filename": format!("studio/0/{}", photo.name),
        "file_size": photo.bytes,
        "content_type": photo.mime,
        "width": photo.width,
        "height": photo.height,
    }))
}
