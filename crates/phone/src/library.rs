use std::collections::{BTreeMap, BTreeSet};

use astral_core::wire::capture::{CapturedScreen, decode};
use astral_core::wire::replay::{Replay, read};
use astral_core::wire::transcode::map_strings;
use astral_guest::Tree;
use astral_mirror::{HeldRows, Snapshot, VIEWER_NAMES, View, compose};
use serde_json::Value;

const IDENTIFIER: &str = "accessibilityId";

/// Another wording of a text, by the name of the property that holds it.
pub type Reword = fn(&str, &str) -> Option<String>;

struct Source {
    screen: CapturedScreen,
    applied: usize,
    tree: Tree,
    replay: Replay,
    /// What the batches applied so far recorded, once a drawing needed it.
    recorded: Option<Value>,
    reword: Option<Reword>,
}

#[derive(Default)]
pub struct Library {
    sources: BTreeMap<String, Source>,
    pub reword: Option<Reword>,
}

fn in_other_words(
    bytes: &[u8],
    names: &[Option<String>],
    reword: Option<Reword>,
) -> Option<Vec<u8>> {
    let reword = reword?;

    let mut replace = |name: &str, original: &[u8]| {
        reword(name, std::str::from_utf8(original).ok()?).map(String::into_bytes)
    };

    map_strings(bytes, names, &mut replace)
}

impl Source {
    fn new(mut screen: CapturedScreen, reword: Option<Reword>) -> Source {
        for name in VIEWER_NAMES {
            if !screen
                .properties
                .iter()
                .flatten()
                .any(|known| known == name)
            {
                screen.properties.push(Some(name.to_owned()));
            }
        }

        Source {
            applied: 0,
            tree: Tree::default(),
            replay: Replay::with_names(screen.properties.clone()),
            screen,
            reword,
            recorded: None,
        }
    }

    fn advance(&mut self, through: usize) {
        if self.applied > through {
            self.applied = 0;
            self.tree = Tree::default();
            self.replay = Replay::with_names(self.screen.properties.clone());
            self.recorded = None;
        }

        for bytes in &self.screen.batches[self.applied..through] {
            let reworded = in_other_words(bytes, &self.screen.properties, self.reword);
            self.tree.apply(reworded.as_deref().unwrap_or(bytes));

            if let Some(batch) = read(bytes) {
                self.replay.apply_batch(&batch);
                self.recorded = None;
            }
        }

        self.applied = through;
    }
}

/// A screen as it is drawn, with the rows its chat holds.
pub struct Drawn<'a> {
    pub tree: Tree,
    pub names: &'a [Option<String>],
    pub rows: Option<HeldRows>,
}

impl Library {
    pub fn add(&mut self, name: &str, bytes: &[u8]) -> Result<usize, String> {
        let screen = decode(bytes)?;
        let batches = screen.batches.len();
        self.sources
            .insert(name.to_owned(), Source::new(screen, self.reword));

        Ok(batches)
    }

    pub fn has(&self, name: &str) -> bool {
        self.sources.contains_key(name)
    }

    /// Whether an element on any stage of the screen has one of `identifiers`.
    pub fn shows_any(&self, name: &str, identifiers: &BTreeSet<String>) -> bool {
        let Some(source) = self.sources.get(name) else {
            return false;
        };

        let mut is_there = false;

        let mut look = |property: &str, text: &[u8]| {
            is_there = is_there
                || (property == IDENTIFIER
                    && std::str::from_utf8(text).is_ok_and(|text| {
                        identifiers.contains(text.split(':').next().unwrap_or(text))
                    }));

            None
        };

        for batch in &source.screen.batches {
            map_strings(batch, &source.screen.properties, &mut look);
        }

        is_there
    }

    pub fn batches(&self, name: &str) -> usize {
        self.sources
            .get(name)
            .map_or(0, |source| source.screen.batches.len())
    }

    pub fn screen(
        &mut self,
        name: &str,
        through: usize,
        shown: Option<(&Snapshot, &View)>,
    ) -> Option<Drawn<'_>> {
        let source = self.sources.get_mut(name)?;
        source.advance(through.min(source.screen.batches.len()));
        let mut tree = source.tree.clone();
        let mut rows = None;

        if shown.is_some() && source.recorded.is_none() {
            source.recorded = source.replay.tree();
        }

        if let Some((snapshot, view)) = shown
            && let Some(recorded) = &source.recorded
            && let Some(composed) = compose(recorded, &source.screen.properties, snapshot, view)
        {
            let reworded =
                in_other_words(&composed.batch, &source.screen.properties, source.reword);
            tree.apply(reworded.as_deref().unwrap_or(&composed.batch));
            rows = composed.rows;
        }

        Some(Drawn {
            tree,
            names: &source.screen.properties,
            rows,
        })
    }
}
