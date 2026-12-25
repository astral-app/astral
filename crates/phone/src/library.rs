use std::collections::BTreeMap;

use astral_core::wire::capture::{CapturedScreen, decode};
use astral_core::wire::replay::{Replay, read};
use astral_guest::Tree;
use astral_mirror::{Snapshot, VIEWER_NAMES, View, compose};

struct Source {
    screen: CapturedScreen,
    applied: usize,
    tree: Tree,
    replay: Replay,
}

#[derive(Default)]
pub struct Library {
    sources: BTreeMap<String, Source>,
}

impl Source {
    fn new(mut screen: CapturedScreen) -> Source {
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
        }
    }

    fn advance(&mut self, through: usize) {
        if self.applied > through {
            self.applied = 0;
            self.tree = Tree::default();
            self.replay = Replay::with_names(self.screen.properties.clone());
        }

        for bytes in &self.screen.batches[self.applied..through] {
            self.tree.apply(bytes);

            if let Some(batch) = read(bytes) {
                self.replay.apply_batch(&batch);
            }
        }

        self.applied = through;
    }
}

impl Library {
    pub fn add(&mut self, name: &str, bytes: &[u8]) -> Result<usize, String> {
        let screen = decode(bytes)?;
        let batches = screen.batches.len();
        self.sources.insert(name.to_owned(), Source::new(screen));

        Ok(batches)
    }

    pub fn has(&self, name: &str) -> bool {
        self.sources.contains_key(name)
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
    ) -> Option<(Tree, &[Option<String>])> {
        let source = self.sources.get_mut(name)?;
        source.advance(through.min(source.screen.batches.len()));
        let mut tree = source.tree.clone();

        if let Some((snapshot, view)) = shown
            && let Some(replayed) = source.replay.tree()
            && let Some(batch) = compose(&replayed, &source.screen.properties, snapshot, view)
        {
            tree.apply(&batch);
        }

        Some((tree, &source.screen.properties))
    }
}
