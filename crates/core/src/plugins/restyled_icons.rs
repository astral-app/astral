//! Discord's own icons, redrawn by the recipe of an icon pack and kept on disk.

use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

pub use astral_icon_recipe::Picture;
use astral_icon_recipe::{Recipe, restyled};

use crate::support::{disk, executor, files};

/// Readers draw icons with this many pixels for every point.
pub const SCALE: u32 = 3;

const FOLDER: &str = "restyled-icons";
const DRAWN: &str = "@3x.png";
const LEFT_ALONE: &str = ".original";
const MOST_ICONS: usize = 1500;
const LARGEST_SIDE: usize = 192;

/// Raised when the same recipe draws differently than before.
const REVISION: u32 = 1;

/// Screens ask for their icons one after another, so the first request waits for the rest.
const GATHERING: Duration = Duration::from_millis(100);

/// Draws the icon Discord ships under a name. It is only called away from the main thread.
pub type Reader = fn(&str) -> Option<Picture>;

static READER: OnceLock<Reader> = OnceLock::new();
static BATCH: Mutex<Option<Batch>> = Mutex::new(None);

struct Batch {
    folder: PathBuf,
    recipe: Recipe,
    finished: HashMap<String, bool>,
    asked: HashSet<String>,
    waiting: VecDeque<String>,
    is_drawing: bool,
}

#[derive(Default)]
struct Totals {
    drawn: usize,
    left_alone: usize,
    unread: usize,
    reading: Duration,
}

pub fn set_reader(reader: Reader) {
    let _ = READER.set(reader);
}

fn batch() -> MutexGuard<'static, Option<Batch>> {
    BATCH.lock().unwrap_or_else(PoisonError::into_inner)
}

fn folder_name(recipe: &Recipe, build: &str) -> String {
    let mut hasher = DefaultHasher::new();
    REVISION.hash(&mut hasher);
    build.hash(&mut hasher);
    format!("{recipe:?}").hash(&mut hasher);

    format!("{:016x}", hasher.finish())
}

fn finished_in(folder: &Path) -> HashMap<String, bool> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let file = entry.file_name().into_string().ok()?;

            file.strip_suffix(DRAWN)
                .map(|name| (name.to_owned(), true))
                .or_else(|| Some((file.strip_suffix(LEFT_ALONE)?.to_owned(), false)))
        })
        .collect()
}

/// Only the icons of one recipe and one Discord build are kept.
fn remove_others(root: &Path, kept: &Path) {
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        if entry.path() != kept {
            let _ = disk::remove_dir_all(&entry.path());
        }
    }
}

impl Batch {
    fn open(folder: PathBuf, recipe: &Recipe) -> Self {
        Self {
            finished: finished_in(&folder),
            folder,
            recipe: recipe.clone(),
            asked: HashSet::new(),
            waiting: VecDeque::new(),
            is_drawing: false,
        }
    }

    fn file(&self, name: &str, ending: &str) -> PathBuf {
        self.folder.join(format!("{name}{ending}"))
    }

    fn ask(&mut self, name: &str) -> bool {
        if self.asked.len() + self.finished.len() >= MOST_ICONS
            || !self.asked.insert(name.to_owned())
        {
            return false;
        }

        self.waiting.push_back(name.to_owned());

        !std::mem::replace(&mut self.is_drawing, true)
    }
}

fn next(folder: &Path) -> Option<(String, Recipe)> {
    let mut held = batch();
    let current = held.as_mut().filter(|current| current.folder == folder)?;
    let name = current.waiting.pop_front();
    current.is_drawing = name.is_some();

    name.map(|name| (name, current.recipe.clone()))
}

fn keep(folder: &Path, name: &str, png: Option<&[u8]>) {
    let mut held = batch();

    let Some(current) = held.as_mut().filter(|current| current.folder == folder) else {
        return;
    };

    let ending = if png.is_some() { DRAWN } else { LEFT_ALONE };

    if files::write_atomically(&current.file(name, ending), png.unwrap_or_default()) {
        current.finished.insert(name.to_owned(), png.is_some());
    }
}

fn fits(picture: &Picture) -> bool {
    picture.width.max(picture.height) <= LARGEST_SIDE
}

fn draw(folder: &Path, reader: Reader) -> Totals {
    let mut totals = Totals::default();

    while let Some((name, recipe)) = next(folder) {
        let started = Instant::now();
        let picture = reader(&name);
        totals.reading += started.elapsed();

        let Some(picture) = picture else {
            totals.unread += 1;
            continue;
        };

        let png = Some(picture)
            .filter(fits)
            .and_then(|picture| restyled(&picture, &recipe))
            .and_then(|picture| {
                crate::render::convert::png_of(&picture.pixels, picture.width, picture.height)
            });

        if png.is_some() {
            totals.drawn += 1;
        } else {
            totals.left_alone += 1;
        }

        keep(folder, &name, png.as_deref());
    }

    totals
}

fn draw_all(folder: &Path, reader: Reader) {
    if let Some(root) = folder.parent() {
        remove_others(root, folder);
    }

    let _ = disk::create_dir_all(folder);
    let started = Instant::now();
    let totals = draw(folder, reader);
    crate::app::host::log(&format!(
        "Restyled {} icons in {} ms, {} ms of it reading; {} have colours of their own, {} could not be read",
        totals.drawn,
        started.elapsed().as_millis(),
        totals.reading.as_millis(),
        totals.left_alone,
        totals.unread,
    ));

    if totals.drawn > 0 {
        crate::app::show_restyled_icons();
    }
}

fn open<'held>(held: &'held mut Option<Batch>, folder: &Path, recipe: &Recipe) -> &'held mut Batch {
    if held
        .as_ref()
        .is_some_and(|current| current.folder != folder)
    {
        *held = None;
    }

    held.get_or_insert_with(|| Batch::open(folder.to_owned(), recipe))
}

/// The icons that have been redrawn by a recipe so far.
pub fn drawn(state: &Path, build: &str, recipe: &Recipe) -> Vec<String> {
    let folder = state.join(FOLDER).join(folder_name(recipe, build));

    open(&mut batch(), &folder, recipe)
        .finished
        .iter()
        .filter(|(_, is_drawn)| **is_drawn)
        .map(|(name, _)| name.clone())
        .collect()
}

/// The restyled icon, or nothing while Discord's own has to do. Asking for one gets it drawn.
pub fn path(state: &Path, build: &str, recipe: &Recipe, name: &str) -> Option<String> {
    let reader = *READER.get()?;
    let folder = state.join(FOLDER).join(folder_name(recipe, build));
    let mut held = batch();

    let current = open(&mut held, &folder, recipe);

    if let Some(is_drawn) = current.finished.get(name) {
        return is_drawn.then(|| current.file(name, DRAWN).to_string_lossy().into_owned());
    }

    if current.ask(name) {
        drop(held);
        executor::after(GATHERING, move || draw_all(&folder, reader));
    }

    None
}
