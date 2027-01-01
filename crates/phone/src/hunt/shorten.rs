//! Cuts a failing addon down to the lines that matter, by leaving parts of its code out as long as it still fails the
//! same way.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use astral_core::lua::branches;
use astral_core::lua::host;
use serde::Serialize;

use super::{Attempt, Failure, Hunt};
use crate::simulator::Simulator;

const MAIN: &str = "main.lua";
const CODE: &str = ".lua";
const CLOSERS: [&str; 8] = ["end", "}", ")", "]", "until", "else", "elseif", "case"];

/// A failing addon and how much of it is left.
#[derive(Clone, Debug, Serialize)]
pub struct Shortened {
    /// The code that is left, by path.
    pub files: BTreeMap<String, String>,
    pub lines: usize,
    pub lines_before: usize,
    pub tries: usize,
    /// Whether nothing more can be left out.
    pub done: bool,
    pub failure: Failure,
}

/// Something to leave out: a whole file, lines of one that follow each other, only the first and the last of them, or
/// any lines.
#[derive(Clone, Debug)]
enum Cut {
    File(String),
    Lines(String, usize, usize),
    Around(String, usize, usize),
    Each(String, Vec<usize>),
}

pub struct Shortening {
    hunt: Hunt,
    folder: PathBuf,
    attempt: Attempt,
    failure: Failure,
    cause: String,
    files: BTreeMap<String, String>,
    lines_before: usize,
    waiting: Vec<Cut>,
    has_changed: bool,
    tries: usize,
    done: bool,
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn closes(line: &str) -> bool {
    let line = line.trim_start();

    CLOSERS.iter().any(|closer| {
        line.strip_prefix(closer).is_some_and(|rest| {
            !rest.starts_with(|next: char| next.is_alphanumeric() || next == '_')
        })
    })
}

/// The last line of what begins at `first`, by how the code is indented.
fn last_line(lines: &[&str], first: usize) -> usize {
    let depth = indent(lines[first]);
    let mut last = first;

    for (at, line) in lines.iter().enumerate().skip(first + 1) {
        if line.trim().is_empty() {
            continue;
        }

        if indent(line) < depth || (indent(line) == depth && !closes(line)) {
            break;
        }

        last = at;
    }

    last
}

/// What can be left out of a file, the longest first.
fn cuts(path: &str, text: &str) -> Vec<Cut> {
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks: Vec<(usize, usize)> = (0..lines.len())
        .filter(|at| !lines[*at].trim().is_empty())
        .map(|at| (at, last_line(&lines, at)))
        .collect();
    blocks.sort_by_key(|(first, last)| (usize::MAX - (last - first), usize::MAX - first));

    blocks
        .into_iter()
        .flat_map(|(first, last)| {
            let whole = Cut::Lines(path.to_owned(), first, last);
            let around = (last > first + 1).then(|| Cut::Around(path.to_owned(), first, last));

            core::iter::once(whole).chain(around)
        })
        .collect()
}

fn without(text: &str, is_left_out: impl Fn(usize) -> bool) -> String {
    text.lines()
        .enumerate()
        .filter(|(at, _)| !is_left_out(*at))
        .flat_map(|(_, line)| [line, "\n"])
        .collect()
}

fn read_code(folder: &Path, below: &Path, files: &mut BTreeMap<String, String>) {
    for entry in std::fs::read_dir(below).into_iter().flatten().flatten() {
        let path = entry.path();

        if path.is_dir() {
            read_code(folder, &path, files);
            continue;
        }

        let Some(name) = path
            .strip_prefix(folder)
            .ok()
            .and_then(Path::to_str)
            .filter(|name| name.ends_with(CODE) && !name.starts_with("tests/"))
        else {
            continue;
        };

        if let Ok(text) = std::fs::read_to_string(&path) {
            files.insert(name.to_owned(), text);
        }
    }
}

fn count(files: &BTreeMap<String, String>) -> usize {
    files
        .values()
        .flat_map(|text| text.lines())
        .filter(|line| !line.trim().is_empty())
        .count()
}

impl Shortening {
    /// Gets ready to shorten `plugin`, which fails when `attempt` is done. The phone's copy of its code changes.
    pub fn begin(
        simulator: &mut Simulator,
        plugin: &str,
        attempt: Attempt,
    ) -> Result<Self, String> {
        let mut hunt = Hunt::begin(simulator, plugin, 1)?;
        branches::set_hunting(false);
        host::reload(plugin);
        let failure = hunt
            .try_out(simulator, &attempt)
            .ok_or("It does not fail any more")?;
        let folder = {
            let _held = host::lock();
            let found = host::find(plugin).ok_or_else(|| format!("{plugin} is not installed"))?;

            PathBuf::from(unsafe { &(*found).package.directory })
        };
        let mut files = BTreeMap::new();
        read_code(&folder, &folder, &mut files);
        let waiting = files
            .iter()
            .flat_map(|(path, text)| cuts(path, text))
            .rev()
            .chain(
                files
                    .keys()
                    .filter(|path| *path != MAIN)
                    .cloned()
                    .map(Cut::File),
            )
            .collect();

        Ok(Self {
            lines_before: count(&files),
            cause: failure.cause(),
            hunt,
            folder,
            attempt,
            failure,
            files,
            waiting,
            has_changed: false,
            tries: 0,
            done: false,
        })
    }

    fn write(&self, files: &BTreeMap<String, String>) {
        for path in self.files.keys() {
            if !files.contains_key(path) {
                let _ = std::fs::remove_file(self.folder.join(path));
            }
        }

        for (path, text) in files {
            let _ = std::fs::write(self.folder.join(path), text);
        }

        host::reload(&self.hunt.plugin);
    }

    /// Leaves something out for good when the addon still fails the same way without it.
    fn try_cut(&mut self, simulator: &mut Simulator, cut: &Cut) -> bool {
        let mut fewer = self.files.clone();

        match cut {
            Cut::File(path) => {
                fewer.remove(path);
            }
            Cut::Lines(path, first, last) => {
                let text = without(&self.files[path], |at| (*first..=*last).contains(&at));
                fewer.insert(path.clone(), text);
            }
            Cut::Around(path, first, last) => {
                let text = without(&self.files[path], |at| at == *first || at == *last);
                fewer.insert(path.clone(), text);
            }
            Cut::Each(path, lines) => {
                let text = without(&self.files[path], |at| lines.contains(&at));
                fewer.insert(path.clone(), text);
            }
        }

        self.tries += 1;
        self.write(&fewer);
        let failure = self.hunt.try_out(simulator, &self.attempt);

        match failure
            .filter(|failure| failure.cause() == self.cause && failure.stage == self.failure.stage)
        {
            Some(failure) => {
                self.failure = failure;
                self.files = fewer;
                self.has_changed = true;
                true
            }
            None => {
                let whole = core::mem::replace(&mut self.files, fewer);
                self.write(&whole);
                self.files = whole;
                false
            }
        }
    }

    fn drop_blank_lines(&mut self, simulator: &mut Simulator) {
        for path in self.files.keys().cloned().collect::<Vec<_>>() {
            let text = self.files[&path].clone();
            let blank: Vec<usize> = text
                .lines()
                .enumerate()
                .filter(|(_, line)| line.trim().is_empty())
                .map(|(at, _)| at)
                .collect();

            if !blank.is_empty() {
                self.try_cut(simulator, &Cut::Each(path, blank));
            }
        }
    }

    fn plan(&mut self) {
        self.waiting = self
            .files
            .iter()
            .flat_map(|(path, text)| cuts(path, text))
            .rev()
            .collect();
    }

    /// Tries to leave out some more.
    pub fn step(&mut self, simulator: &mut Simulator, tries: usize) -> Shortened {
        simulator.set_unseen(true);

        for _ in 0..tries {
            let Some(cut) = self.waiting.pop() else {
                if !core::mem::take(&mut self.has_changed) {
                    self.drop_blank_lines(simulator);
                    self.done = true;
                    break;
                }

                self.plan();
                continue;
            };

            if self.try_cut(simulator, &cut) {
                self.after(&cut);
            }
        }

        simulator.set_unseen(false);

        Shortened {
            files: self.files.clone(),
            lines: count(&self.files),
            lines_before: self.lines_before,
            tries: self.tries,
            done: self.done,
            failure: self.failure.clone(),
        }
    }

    /// Moves the cuts that are still to be tried to where their lines are now.
    fn after(&mut self, done: &Cut) {
        let (path, gone): (&String, Vec<usize>) = match done {
            Cut::File(path) => (path, Vec::new()),
            Cut::Lines(path, first, last) => (path, (*first..=*last).collect()),
            Cut::Around(path, first, last) => (path, vec![*first, *last]),
            Cut::Each(path, lines) => (path, lines.clone()),
        };
        let is_file = matches!(done, Cut::File(_));
        let moved = |at: usize| {
            (!gone.contains(&at)).then(|| at - gone.iter().filter(|line| **line < at).count())
        };

        self.waiting = core::mem::take(&mut self.waiting)
            .into_iter()
            .filter_map(|cut| match cut {
                Cut::Lines(other, first, last) if other == *path => (!is_file)
                    .then(|| Some(Cut::Lines(other, moved(first)?, moved(last)?)))
                    .flatten(),
                Cut::Around(other, first, last) if other == *path => (!is_file)
                    .then(|| Some(Cut::Around(other, moved(first)?, moved(last)?)))
                    .flatten(),
                cut => Some(cut),
            })
            .collect();
    }

    /// The addon's folder, whose code is what is left.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn end(self, simulator: &mut Simulator) {
        self.hunt.end(simulator);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "local a = 1\n\nif a then\n\tfor _ in pairs({}) do\n\t\tprint(a)\n\tend\nelse\n\tprint(2)\nend\nendless()\n";

    #[test]
    fn a_block_ends_with_its_last_closer() {
        let lines: Vec<&str> = CODE.lines().collect();
        assert_eq!(last_line(&lines, 0), 0);
        assert_eq!(last_line(&lines, 2), 8);
        assert_eq!(last_line(&lines, 3), 5);
        assert_eq!(last_line(&lines, 9), 9);
    }

    #[test]
    fn the_longest_part_is_tried_first() {
        assert!(matches!(
            cuts("main.lua", CODE).first(),
            Some(Cut::Lines(_, 2, 8))
        ));
    }
}
