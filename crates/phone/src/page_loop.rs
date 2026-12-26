//! Decides for the browser what the phone's page does next: which frames replace others, how they
//! reach the painter, when to wake again and when to save.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::delivery::Delivery;
use crate::simulator::Frame;

const MOVING_MS: f64 = 8.0;
const LONGEST_SLEEP_MS: f64 = 60_000.0;
const SAVE_AFTER_MS: f64 = 750.0;
const REBUILT_FOLDERS: [&str; 5] = ["plugins/", "internal/", "bytecode/", "discord/", "catalog/"];
const REBUILT_FILES: [&str; 3] = ["launch-guard.toml", "dev-pairing-code", "plugin-trace"];
const REBUILT_ENDING: &str = "-shm";

/// A drawing of one page, which a later one of the same page replaces.
pub trait Drawing: Clone {
    fn page(&self) -> u64;
}

impl Drawing for Frame {
    fn page(&self) -> u64 {
        self.page
    }
}

/// What the page can tell about its painter right now.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Painter {
    /// Whether pictures the frames need were just sent by message, which shared memory would overtake.
    pub fresh_pictures: bool,
    /// Whether everything written to shared memory was read, or nothing without shared memory.
    pub taken: Option<bool>,
}

/// How frames reach the painter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// Written to shared memory, over what the painter has not read.
    Shared,
    Message,
}

/// The phone's frames on their way to the painter.
#[derive(Serialize)]
pub struct Shown {
    pub way: Way,
    pub frames: Vec<Frame>,
}

impl From<(Way, Vec<Frame>)> for Shown {
    fn from((way, frames): (Way, Vec<Frame>)) -> Self {
        Self { way, frames }
    }
}

/// What the browser does after the phone woke.
#[derive(Clone, Debug, Serialize)]
pub struct Turn {
    pub requests: Vec<Value>,
    pub effects: Vec<Value>,
    pub pictures: Vec<String>,
    pub shows: bool,
    pub wake_ms: Option<f64>,
    pub save_ms: Option<f64>,
}

pub struct PageLoop<F> {
    kept: Vec<F>,
    unread: Vec<F>,
    is_drawing: bool,
    is_saving: bool,
}

impl<F> Default for PageLoop<F> {
    fn default() -> Self {
        Self::new()
    }
}

impl<F> PageLoop<F> {
    pub const fn new() -> Self {
        Self {
            kept: Vec::new(),
            unread: Vec::new(),
            is_drawing: false,
            is_saving: false,
        }
    }

    /// Starts the wait before a save, unless one runs.
    fn save_ms(&mut self) -> Option<f64> {
        (!std::mem::replace(&mut self.is_saving, true)).then_some(SAVE_AFTER_MS)
    }

    pub fn saved(&mut self) {
        self.is_saving = false;
    }
}

fn collapse<F: Drawing>(into: &mut Vec<F>, frames: impl IntoIterator<Item = F>) {
    for frame in frames {
        if into.last().map(Drawing::page) == Some(frame.page()) {
            into.pop();
        }

        into.push(frame);
    }
}

impl<F: Drawing> PageLoop<F> {
    pub fn keep(&mut self, frames: Vec<F>) {
        collapse(&mut self.kept, frames);
    }

    /// Hands over the waiting frames, or nothing while the painter is busy with the last ones.
    pub fn show(&mut self, painter: Painter) -> Option<(Way, Vec<F>)> {
        if self.kept.is_empty() {
            return None;
        }

        if let (false, Some(taken)) = (painter.fresh_pictures, painter.taken) {
            if taken {
                self.unread.clear();
            }

            collapse(&mut self.unread, std::mem::take(&mut self.kept));

            return Some((Way::Shared, self.unread.clone()));
        }

        self.by_message()
    }

    /// Hands over by message what did not fit in shared memory.
    pub fn did_not_fit(&mut self) -> Option<(Way, Vec<F>)> {
        self.kept = std::mem::take(&mut self.unread);

        self.by_message()
    }

    pub fn drawn(&mut self) {
        self.is_drawing = false;
    }

    fn by_message(&mut self) -> Option<(Way, Vec<F>)> {
        if self.is_drawing {
            return None;
        }

        self.is_drawing = true;

        Some((Way::Message, std::mem::take(&mut self.kept)))
    }
}

impl PageLoop<Frame> {
    pub fn woke(&mut self, delivery: Delivery) -> Turn {
        self.keep(delivery.frames);

        Turn {
            requests: delivery.requests,
            effects: delivery.effects,
            pictures: delivery.pictures.into_iter().collect(),
            shows: !self.kept.is_empty(),
            wake_ms: delivery
                .next
                .map(|next| next.clamp(MOVING_MS, LONGEST_SLEEP_MS)),
            save_ms: self.save_ms(),
        }
    }
}

/// Whether a file holds what people or addons saved, rather than what core writes again on each start.
pub fn is_kept(path: &str) -> bool {
    !REBUILT_FOLDERS
        .iter()
        .any(|folder| path.starts_with(folder))
        && !REBUILT_FILES.contains(&path)
        && !path.ends_with(REBUILT_ENDING)
}
