use core::ffi::c_int;
use std::collections::{BTreeMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use astral_pluto_vm::marks::{self, Marks};

use super::{Plugin, Stage, boundary};
use crate::api as lua;
use crate::handle::Lua;

const ANSWER_LIFETIME: Duration = Duration::from_secs(30);
const MOST_ANSWERS: usize = 256;
const MOST_WAITING: usize = 64;
const DEEPEST_VALUE: usize = 8;

/// Leaves the lock free for as long as a slice holds it.
const BETWEEN_SLICES: Duration = Duration::from_millis(2);

static EDITION: AtomicU64 = AtomicU64::new(0);

/// Asks slow callbacks again, since what they answer from may have changed.
pub(crate) fn outdate_answers() {
    EDITION.fetch_add(1, Ordering::Relaxed);
}

pub(super) fn edition() -> u64 {
    EDITION.load(Ordering::Relaxed)
}

/// The callbacks that run while Discord draws a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    NodePatch,
    NodeInsert,
    MessageBackground,
    TextTransform,
    StyleText,
    Relabel,
}

impl Part {
    pub(crate) fn stage(self) -> &'static str {
        match self {
            Part::NodePatch => "node patch",
            Part::NodeInsert => "node insert",
            Part::MessageBackground => "message background",
            Part::TextTransform => "text transform",
            Part::StyleText => "style_text",
            Part::Relabel => "relabel",
        }
    }

    fn has_a_boundary(self) -> bool {
        matches!(self, Part::NodePatch | Part::NodeInsert)
    }

    fn stops_the_plugin(self) -> bool {
        !matches!(self, Part::StyleText | Part::Relabel)
    }
}

/// What a callback answered after its frame was drawn.
struct Answer {
    reference: c_int,
    fingerprint: u64,
    edition: u64,
    finished: Instant,
}

impl Answer {
    fn is_current(&self) -> bool {
        self.edition == edition() && self.finished.elapsed() < ANSWER_LIFETIME
    }
}

/// A call a frame asked for. `question` tells its arguments from others, once that matters.
struct Paused {
    rest: c_int,
    question: Option<u64>,
    marks: Marks,
    remaining: c_int,
    edition: u64,
}

struct Waiting {
    arguments: Vec<c_int>,
    question: u64,
    marks: Marks,
}

/// The calls of one callback that are finished between frames.
struct Backlog {
    part: Part,
    paused: Option<Paused>,
    waiting: VecDeque<Waiting>,
    has_news: bool,
}

impl Backlog {
    fn expects(&self, question: u64) -> bool {
        self.waiting.iter().any(|call| call.question == question)
            || self
                .paused
                .as_ref()
                .is_some_and(|call| call.question == Some(question) && call.edition == edition())
    }

    fn into_references(self) -> impl Iterator<Item = c_int> {
        self.paused
            .map(|call| call.rest)
            .into_iter()
            .chain(self.waiting.into_iter().flat_map(|call| call.arguments))
    }

    fn is_empty(&self) -> bool {
        self.paused.is_none() && self.waiting.is_empty()
    }
}

/// How a plugin's callbacks keep up with the frames they are drawn in.
#[derive(Default)]
pub struct Drawing {
    was_ever_late: bool,
    answers: BTreeMap<(c_int, u64), Answer>,
    backlogs: BTreeMap<c_int, Backlog>,
}

impl Drawing {
    pub(crate) fn into_references(self) -> impl Iterator<Item = c_int> {
        let answers = self.answers.into_values().map(|answer| answer.reference);
        let unfinished = self
            .backlogs
            .into_values()
            .flat_map(Backlog::into_references);

        answers.chain(unfinished)
    }

    fn push_last_answer(&self, lua: &mut Lua, callback: c_int, question: Option<u64>) {
        match question.and_then(|question| self.answers.get(&(callback, question))) {
            Some(answer) => lua.push_reference(answer.reference),
            None => lua.push_nil(),
        }
    }

    /// Keeps the answer on top of the stack. Returns whether it is a new one.
    fn remember(&mut self, lua: &mut Lua, key: (c_int, u64), edition: u64) -> bool {
        let fingerprint = fingerprint(lua, -1, DEEPEST_VALUE);

        let answer = Answer {
            reference: lua.reference_at(-1),
            fingerprint,
            edition,
            finished: Instant::now(),
        };

        let before = self.answers.insert(key, answer);

        if let Some(before) = &before {
            lua.release(before.reference);
        }

        if self.answers.len() > MOST_ANSWERS {
            self.forget_oldest(lua);
        }

        before.is_none_or(|before| before.fingerprint != fingerprint)
    }

    fn forget_oldest(&mut self, lua: &mut Lua) {
        let oldest = self
            .answers
            .iter()
            .min_by_key(|(_, answer)| answer.finished)
            .map(|(key, _)| *key);

        self.forget(lua, oldest);
    }

    /// Drops the answers and unfinished calls of a callback that was taken away.
    pub(super) fn forget_callback(&mut self, lua: &mut Lua, callback: c_int) {
        let answers = self
            .answers
            .extract_if(.., |(owner, _), _| *owner == callback)
            .map(|(_, answer)| answer.reference);
        let unfinished = self
            .backlogs
            .remove(&callback)
            .into_iter()
            .flat_map(Backlog::into_references);

        for reference in answers.chain(unfinished) {
            lua.release(reference);
        }
    }

    fn forget(&mut self, lua: &mut Lua, key: Option<(c_int, u64)>) {
        if let Some(answer) = key.and_then(|key| self.answers.remove(&key)) {
            lua.release(answer.reference);
        }
    }
}

/// Tells values apart by what they hold. Functions and userdata only count as such.
fn fingerprint(lua: &mut Lua, index: c_int, depth: usize) -> u64 {
    let index = lua.absolute(index);
    let kind = lua.kind(index);
    let mut hasher = DefaultHasher::new();
    kind.hash(&mut hasher);

    match kind {
        lua::Type::Boolean => lua.to_bool(index).hash(&mut hasher),
        lua::Type::Number => {
            lua.integer(index).hash(&mut hasher);
            lua.to_number(index).to_bits().hash(&mut hasher);
        }
        lua::Type::String => lua.bytes(index).hash(&mut hasher),
        lua::Type::Table if depth > 0 => {
            let mut entries = 0u64;
            lua.push_nil();

            while lua.next(index) {
                let key = fingerprint(lua, -2, depth - 1);
                let value = fingerprint(lua, -1, depth - 1);
                let mut entry = DefaultHasher::new();
                (key, value).hash(&mut entry);
                entries = entries.wrapping_add(entry.finish());
                lua.pop(1);
            }

            entries.hash(&mut hasher);
        }
        _ => {}
    }

    hasher.finish()
}

fn question(lua: &mut Lua, arguments: c_int) -> u64 {
    let mut hasher = DefaultHasher::new();

    for index in -arguments..0 {
        fingerprint(lua, index, DEEPEST_VALUE).hash(&mut hasher);
    }

    hasher.finish()
}

/// Calls the function and its arguments on the stack for one result, like `host::call`. A callback
/// that holds up the frame too long goes on after it: the frame gets its last answer or nil, and
/// is drawn again when there is a new one. `Paused` also stands for an answer from an earlier call.
pub(crate) fn call(plugin: *mut Plugin, callback: c_int, arguments: c_int, part: Part) -> Stage {
    let Some(mut lua) = (unsafe { (*plugin).lua() }) else {
        return Stage::Failed;
    };

    let drawing = unsafe { &mut (*plugin).drawing };
    let question = drawing.was_ever_late.then(|| question(&mut lua, arguments));
    let key = question.map(|question| (callback, question));

    if let Some(answer) = key
        .and_then(|key| drawing.answers.get(&key))
        .filter(|answer| answer.is_current())
    {
        lua.pop(arguments + 1);
        lua.push_reference(answer.reference);
        return Stage::Paused;
    }

    if let (Some(backlog), Some(question)) = (drawing.backlogs.get_mut(&callback), question) {
        wait(&mut lua, backlog, arguments, question);
        drawing.push_last_answer(&mut lua, callback, Some(question));
        return Stage::Paused;
    }

    let edition = edition();
    let ran = run(plugin, part, |sandbox| sandbox.draw(arguments, 1));
    let drawing = unsafe { &mut (*plugin).drawing };

    match ran {
        (Stage::Failed, _) => Stage::Failed,
        (Stage::Finished, _) => {
            drawing.forget(&mut lua, key);
            Stage::Finished
        }
        (Stage::Paused, remaining) => {
            drawing.was_ever_late = true;
            drawing.backlogs.insert(
                callback,
                Backlog {
                    part,
                    paused: Some(Paused {
                        rest: lua.reference(),
                        question,
                        marks: marks::current(),
                        remaining,
                        edition,
                    }),
                    waiting: VecDeque::new(),
                    has_news: false,
                },
            );
            drawing.push_last_answer(&mut lua, callback, question);
            go_on_later(unsafe { &*plugin }, callback);
            Stage::Paused
        }
    }
}

fn run(
    plugin: *mut Plugin,
    part: Part,
    work: impl FnOnce(&mut crate::sandbox::Sandbox) -> crate::sandbox::Ran,
) -> (Stage, c_int) {
    let mut remaining = 0;
    let stage = super::run_stage(plugin, None, 1, part.stage(), |sandbox| {
        let ran = work(sandbox);
        remaining = sandbox.remaining();
        ran
    });

    (stage, remaining)
}

/// Takes a function and its arguments off the stack, for a call after the unfinished ones.
fn wait(lua: &mut Lua, backlog: &mut Backlog, arguments: c_int, question: u64) {
    if backlog.expects(question) || backlog.waiting.len() >= MOST_WAITING {
        backlog.has_news |= backlog.waiting.len() >= MOST_WAITING;
        lua.pop(arguments + 1);
        return;
    }

    let mut references: Vec<c_int> = (0..arguments).map(|_| lua.reference()).collect();
    references.reverse();
    lua.pop(1);
    backlog.waiting.push_back(Waiting {
        arguments: references,
        question,
        marks: marks::current(),
    });
}

fn go_on_later(plugin: &Plugin, callback: c_int) {
    let identifier = plugin.identifier().to_owned();
    crate::support::executor::after(BETWEEN_SLICES, move || go_on(&identifier, callback));
}

fn go_on(identifier: &str, callback: c_int) {
    let _held = super::lock();

    let Some(plugin) = super::plugins()
        .into_iter()
        .find(|plugin| unsafe { (**plugin).running() && (**plugin).identifier() == identifier })
    else {
        return;
    };

    let Some(mut lua) = (unsafe { (*plugin).lua() }) else {
        return;
    };

    let top = lua.top();
    run_slice(plugin, &mut lua, callback);

    if unsafe { (*plugin).running() } {
        lua.set_top(top);
        settle(plugin, callback);
    }
}

fn run_slice(plugin: *mut Plugin, lua: &mut Lua, callback: c_int) {
    let Some(backlog) = (unsafe { (*plugin).drawing.backlogs.get_mut(&callback) }) else {
        return;
    };

    let part = backlog.part;

    let (question, marks, started, ran) = if let Some(call) = backlog.paused.take() {
        lua.push_reference(call.rest);
        lua.release(call.rest);
        let _marks = marks::Scope::with(call.marks);
        let ran = run(plugin, part, |sandbox| sandbox.resume(1, call.remaining));
        (call.question, call.marks, call.edition, ran)
    } else if let Some(call) = backlog.waiting.pop_front() {
        let started = edition();
        let arguments = call.arguments.len() as c_int;
        lua.push_reference(callback);

        for reference in call.arguments {
            lua.push_reference(reference);
            lua.release(reference);
        }

        let _marks = marks::Scope::with(call.marks);
        let ran = run(plugin, part, |sandbox| sandbox.draw(arguments, 1));
        (Some(call.question), call.marks, started, ran)
    } else {
        return;
    };

    if part.has_a_boundary() && ran.0 != Stage::Paused {
        boundary::record(plugin, callback, part.stage(), ran.0 == Stage::Finished);
    }

    let drawing = unsafe { &mut (*plugin).drawing };

    match ran {
        (Stage::Paused, remaining) => {
            let rest = lua.reference();

            if let Some(backlog) = drawing.backlogs.get_mut(&callback) {
                backlog.paused = Some(Paused {
                    rest,
                    question,
                    marks,
                    remaining,
                    edition: started,
                });
            }
        }
        (Stage::Finished, _) => {
            let is_news = question
                .is_none_or(|question| drawing.remember(lua, (callback, question), started));

            if let Some(backlog) = drawing.backlogs.get_mut(&callback) {
                backlog.has_news |= is_news;
            }
        }
        (Stage::Failed, _) if part.stops_the_plugin() => super::callback_failed(plugin),
        (Stage::Failed, _) => {
            if unsafe { (*plugin).failed } {
                super::stop_plugin(plugin);
            }
        }
    }
}

/// Goes on with what is left, or shows what is new.
fn settle(plugin: *mut Plugin, callback: c_int) {
    let plugin = unsafe { &mut *plugin };

    let Some(backlog) = plugin.drawing.backlogs.get(&callback) else {
        return;
    };

    if !backlog.is_empty() {
        go_on_later(plugin, callback);
        return;
    }

    let has_news = backlog.has_news;
    plugin.drawing.backlogs.remove(&callback);

    if has_news {
        if plugin.rewrites_message_text() {
            crate::wire::message_text::astral_wire_invalidate_transforms();
        }

        super::redraw();
    }
}
