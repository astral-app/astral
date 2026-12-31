//! Follows text from where it entered an addon to where it is shown: every operation that builds a
//! new text out of one that is followed leaves a note. Only the simulator's build has this.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use crate::load::Proto;
use crate::text::Str;
use crate::value::{Kind, Native, Userdata, Value};
use crate::vm::Frame;

const MOST_NOTES: usize = 1 << 17;
const MOST_BYTES: usize = 24 << 20;
const LONGEST_KEPT: usize = 4096;
const MOST_INPUTS: usize = 64;
const MOST_PLACES: usize = 5;
const LAST_NUMBER: u32 = (1 << 24) - 2;
const FORGOTTEN: u32 = (1 << 24) - 1;
const NOTE_BYTES: usize = 160;
const FROM_NUMBERS: [&str; 2] = ["tostring", "format"];
const FROM_BYTES: &str = "char";
const TELLS_A_TYPE: &str = "type";

/// The number of the note that tells where a text came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Origin([u8; 3]);

impl Origin {
    pub const NONE: Origin = Origin([0; 3]);

    pub fn id(self) -> u32 {
        let [low, middle, high] = self.0;

        u32::from_le_bytes([low, middle, high, 0])
    }

    pub fn is_none(self) -> bool {
        self == Origin::NONE
    }

    fn numbered(id: u32) -> Origin {
        let [low, middle, high, _] = id.to_le_bytes();

        Origin([low, middle, high])
    }
}

/// The start of a text, and how long all of it is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Text {
    pub kept: Rc<[u8]>,
    pub length: usize,
}

impl Text {
    fn of(bytes: &[u8]) -> Text {
        Text {
            kept: bytes[..bytes.len().min(LONGEST_KEPT)].into(),
            length: bytes.len(),
        }
    }

    pub fn is_whole(&self) -> bool {
        self.kept.len() == self.length
    }
}

/// Something an operation built a text out of.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Input {
    /// A text that has a note itself.
    Followed {
        note: u32,
        length: usize,
    },
    /// A text that did not come from outside.
    Plain(Text),
    Number(Text),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Operation {
    /// Texts joined with `..`, in order.
    Join,
    Call(Rc<str>),
    /// Text made from the numbers of its bytes, which are not followed.
    Bytes,
    /// Several texts that belong to one thing, such as an element.
    Together,
    /// Text that came from outside the addon.
    Outside {
        kind: &'static str,
        label: Rc<str>,
        /// Whether it arrived when something happened, unlike text that is only read.
        happened: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub chunk: Rc<str>,
    pub line: i32,
}

#[derive(Clone, Debug)]
pub struct Note {
    pub operation: Operation,
    pub place: Option<Place>,
    pub field: Option<Rc<str>>,
    pub text: Text,
    pub inputs: Rc<[Input]>,
    pub moment: u64,
}

impl Note {
    fn key(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.operation.hash(&mut hasher);
        self.place.hash(&mut hasher);
        self.field.hash(&mut hasher);
        self.text.hash(&mut hasher);
        self.inputs.hash(&mut hasher);
        self.moment.hash(&mut hasher);

        hasher.finish()
    }

    fn bytes(&self) -> usize {
        let inputs: usize = self
            .inputs
            .iter()
            .map(|input| match input {
                Input::Followed { .. } => 0,
                Input::Plain(text) | Input::Number(text) => text.kept.len(),
            })
            .sum();

        NOTE_BYTES + self.text.kept.len() + inputs + size_of_val(&*self.inputs)
    }
}

/// How much is kept now, and how many notes were ever made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub notes: usize,
    pub bytes: usize,
    pub made: u32,
}

#[derive(Default)]
struct Notes {
    kept: VecDeque<(u64, Note)>,
    known: HashMap<u64, u32>,
    first: u32,
    bytes: usize,
    chunks: Vec<Rc<str>>,
}

impl Notes {
    fn next(&self) -> u32 {
        self.first + self.kept.len() as u32
    }

    fn add(&mut self, note: Note) -> u32 {
        let key = note.key();

        if let Some(known) = self.known.get(&key) {
            return *known;
        }

        let id = self.next();

        if id > LAST_NUMBER {
            return FORGOTTEN;
        }

        self.bytes += note.bytes();
        self.known.insert(key, id);
        self.kept.push_back((key, note));

        while self.kept.len() > MOST_NOTES || self.bytes > MOST_BYTES {
            let Some((key, oldest)) = self.kept.pop_front() else {
                break;
            };

            self.bytes -= oldest.bytes();
            self.first += 1;
            self.known.remove(&key);
        }

        id
    }

    fn get(&self, id: u32) -> Option<&Note> {
        let at = id.checked_sub(self.first)?;

        self.kept.get(at as usize).map(|(_, note)| note)
    }

    fn chunk(&mut self, source: &[u8]) -> Rc<str> {
        let name = crate::vm::chunk_id(source);

        if let Some(known) = self.chunks.iter().find(|chunk| ***chunk == *name) {
            return known.clone();
        }

        let chunk: Rc<str> = name.into();
        self.chunks.push(chunk.clone());

        chunk
    }
}

/// Where a function on the stack is. It stays there for as long as the native call it made runs.
#[derive(Clone, Copy)]
struct Running {
    proto: *const Proto,
    pc: usize,
}

/// The native call that runs, and the followed texts it was given or read since.
#[derive(Clone, Default)]
struct Call {
    name: &'static str,
    running: [Option<Running>; MOST_PLACES],
    inputs: Vec<Input>,
    follows: bool,
}

type IsOwn = fn(&str) -> bool;

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static MOMENT: Cell<u64> = const { Cell::new(0) };
    static IS_OWN: Cell<IsOwn> = const { Cell::new(|_| false) };
    static NOTES: RefCell<Notes> = RefCell::default();
    static CALL: RefCell<Option<Call>> = const { RefCell::new(None) };
    static PATH: RefCell<Vec<Rc<str>>> = const { RefCell::new(Vec::new()) };
}

/// Starts following text on this thread. `is_own` names the code whose lines are never told.
pub fn start(is_own: IsOwn) {
    NOTES.with_borrow_mut(|notes| {
        *notes = Notes {
            first: 1,
            ..Notes::default()
        };
    });
    IS_OWN.set(is_own);
    ON.set(true);
}

pub fn stop() {
    ON.set(false);
    NOTES.take();
}

#[inline(always)]
pub fn is_on() -> bool {
    ON.get()
}

/// Says what is happening from here on, which text that comes from outside remembers.
pub fn at_moment(moment: u64) {
    MOMENT.set(moment);
}

pub fn kept() -> Kept {
    NOTES.with_borrow(|notes| Kept {
        notes: notes.kept.len(),
        bytes: notes.bytes,
        made: notes.next().saturating_sub(1),
    })
}

/// The note with this number, unless it was dropped to make room.
pub fn note(id: u32) -> Option<Note> {
    NOTES.with_borrow(|notes| notes.get(id).cloned())
}

fn has_origin(value: &Value) -> bool {
    match value.kind() {
        Kind::Str(text) => !Str::origin(&text).is_none(),
        Kind::Userdata(userdata) => !userdata.origin.get().is_none(),
        _ => false,
    }
}

fn is_number(value: &Value) -> bool {
    matches!(value.kind(), Kind::Int(_) | Kind::Float(_))
}

fn follows(native: &Native, arguments: &[Value]) -> bool {
    if native.name == TELLS_A_TYPE {
        return false;
    }

    !native.origin.is_none()
        || arguments.iter().any(has_origin)
        || native.name == FROM_BYTES
        || (FROM_NUMBERS.contains(&native.name) && arguments.iter().any(is_number))
}

fn input_of(value: &Value) -> Option<Input> {
    match value.kind() {
        Kind::Str(text) => Some(input_of_text(&text)),
        Kind::Userdata(userdata) => followed(userdata.origin.get(), 0),
        Kind::Int(_) | Kind::Float(_) => {
            quiet(|| value.as_bytes()).map(|digits| Input::Number(Text::of(&digits)))
        }
        _ => None,
    }
}

fn followed(origin: Origin, length: usize) -> Option<Input> {
    (!origin.is_none()).then(|| Input::Followed {
        note: origin.id(),
        length,
    })
}

fn input_of_text(text: &Str) -> Input {
    followed(Str::origin(text), text.len()).unwrap_or_else(|| Input::Plain(Text::of(text)))
}

fn running(frames: &[Frame]) -> [Option<Running>; MOST_PLACES] {
    let mut places = [None; MOST_PLACES];

    for (place, frame) in places.iter_mut().zip(frames.iter().rev()) {
        *place = Some(Running {
            proto: crate::shared::ProtoRef::as_ptr(&frame.closure.proto),
            pc: frame.pc,
        });
    }

    places
}

fn place_of(notes: &mut Notes, running: &[Option<Running>; MOST_PLACES]) -> Option<Place> {
    let is_own = IS_OWN.get();

    running.iter().flatten().find_map(|running| {
        let proto = unsafe { &*running.proto };
        let chunk = notes.chunk(&proto.source);

        if is_own(&chunk) {
            return None;
        }

        Some(Place {
            chunk,
            line: proto.running_line(running.pc)?,
        })
    })
}

/// Puts the call back that ran when it was made.
pub(crate) struct Scope {
    before: Option<Option<Call>>,
}

impl Drop for Scope {
    #[inline(always)]
    fn drop(&mut self) {
        if let Some(before) = self.before.take() {
            CALL.set(before);
        }
    }
}

/// Enters a native call: the followed texts it is given are where the texts it makes come from.
#[inline(always)]
pub(crate) fn enter(frames: &[Frame], native: &Native, arguments: &[Value]) -> Scope {
    if !is_on() {
        return Scope { before: None };
    }

    let follows = follows(native, arguments);
    let mut call = Call {
        name: native.name,
        running: running(frames),
        inputs: Vec::new(),
        follows,
    };

    if follows {
        call.inputs.extend(followed(native.origin, 0));
        call.inputs
            .extend(arguments.iter().filter_map(input_of).take(MOST_INPUTS - 1));
    }

    Scope {
        before: Some(CALL.replace(Some(call))),
    }
}

/// Whether the call has to go through the interpreter, which knows the line it is on.
#[inline(always)]
pub(crate) fn needs_place(native: &Native, arguments: &[Value]) -> bool {
    is_on() && follows(native, arguments)
}

fn joins(values: &[Value]) -> bool {
    values
        .iter()
        .any(|value| has_origin(value) || is_number(value))
}

#[inline(always)]
pub(crate) fn needs_place_to_join(values: &[Value]) -> bool {
    is_on() && joins(values)
}

#[inline(always)]
pub(crate) fn joined(frames: &[Frame], values: &[Value], result: &Value) {
    if needs_place_to_join(values) {
        note_joined(frames, values, result);
    }
}

#[inline(always)]
pub(crate) fn joined_pair(frames: &[Frame], left: &Value, right: &Value, result: &Value) {
    if is_on() {
        joined(frames, &[left.clone(), right.clone()], result);
    }
}

fn note_joined(frames: &[Frame], values: &[Value], result: &Value) {
    let Kind::Str(text) = result.kind() else {
        return;
    };

    let inputs = values.iter().filter_map(input_of).collect();
    let origin = write(Operation::Join, &running(frames), &text, inputs, None);
    Str::set_origin(&text, origin);
}

fn write(
    operation: Operation,
    running: &[Option<Running>; MOST_PLACES],
    text: &[u8],
    inputs: Rc<[Input]>,
    field: Option<Rc<str>>,
) -> Origin {
    if text.is_empty() {
        return Origin::NONE;
    }

    NOTES.with_borrow_mut(|notes| {
        let place = place_of(notes, running);

        Origin::numbered(notes.add(Note {
            moment: happening(&operation),
            operation,
            place,
            field,
            text: Text::of(text),
            inputs,
        }))
    })
}

fn path() -> Option<Rc<str>> {
    PATH.with_borrow(|path| (!path.is_empty()).then(|| path.join(".").into()))
}

/// Gives a text the running call made its note.
#[inline(always)]
pub(crate) fn made(text: &Str) {
    if is_on() {
        note_made(text);
    }
}

fn note_made(text: &Str) {
    CALL.with_borrow(|call| {
        let Some(call) = call.as_ref().filter(|call| call.follows) else {
            return;
        };

        let operation = if call.name == FROM_BYTES {
            Operation::Bytes
        } else {
            Operation::Call(call.name.into())
        };

        Str::set_origin(
            text,
            write(
                operation,
                &call.running,
                text,
                call.inputs.as_slice().into(),
                path(),
            ),
        );
    });
}

/// The origin of a function or object the running call makes, such as the iterator of `gmatch`.
#[inline(always)]
pub(crate) fn current() -> Origin {
    if !is_on() {
        return Origin::NONE;
    }

    CALL.with_borrow(|call| {
        call.as_ref()
            .map_or(Origin::NONE, |call| together(&call.inputs))
    })
}

fn together(inputs: &[Input]) -> Origin {
    let mut found: Vec<Input> = Vec::new();

    for input in inputs {
        if matches!(input, Input::Followed { .. }) && !found.contains(input) {
            found.push(input.clone());
        }
    }

    match found.as_slice() {
        [] => Origin::NONE,
        [Input::Followed { note, .. }] => Origin::numbered(*note),
        _ => NOTES.with_borrow_mut(|notes| {
            Origin::numbered(notes.add(Note {
                operation: Operation::Together,
                place: None,
                field: None,
                text: Text::of(&[]),
                inputs: found.into(),
                moment: 0,
            }))
        }),
    }
}

/// One origin for several texts that are shown as one thing.
pub fn of_all(origins: &[Origin]) -> Origin {
    let inputs: Vec<Input> = origins
        .iter()
        .filter_map(|origin| followed(*origin, 0))
        .collect();

    together(&inputs)
}

/// The object a method is called on, which remembers the followed texts it is given.
#[inline(always)]
pub(crate) fn receiver(arguments: &[Value]) -> Option<Rc<Userdata>> {
    if !is_on() {
        return None;
    }

    match arguments.first()?.kind() {
        Kind::Userdata(userdata) => Some((*userdata).clone()),
        _ => None,
    }
}

#[inline(always)]
pub(crate) fn keep(receiver: Option<&Userdata>) {
    if let Some(receiver) = receiver {
        receiver.origin.set(current());
    }
}

/// Counts a text the running call read as one it makes its texts from.
#[inline(always)]
pub fn add(text: &Str) {
    if !is_on() || Str::origin(text).is_none() {
        return;
    }

    let Some(input) = followed(Str::origin(text), text.len()) else {
        return;
    };

    CALL.with_borrow_mut(|call| {
        if let Some(call) = call
            && call.inputs.len() < MOST_INPUTS
            && !call.inputs.contains(&input)
        {
            call.follows = true;
            call.inputs.push(input);
        }
    });
}

/// Whether texts made now get a note, so none that is shared may be handed out instead.
#[inline(always)]
pub fn is_following() -> bool {
    is_on() && CALL.with_borrow(|call| call.as_ref().is_some_and(|call| call.follows))
}

/// Runs `work` without noting the texts it makes, such as names that are kept for later.
pub fn quiet<T>(work: impl FnOnce() -> T) -> T {
    if !is_on() {
        return work();
    }

    let _scope = Scope {
        before: Some(CALL.replace(None)),
    };

    work()
}

/// Leaves the field it was made for when it is dropped.
pub struct Within(bool);

impl Drop for Within {
    fn drop(&mut self) {
        if self.0 {
            PATH.with_borrow_mut(|path| path.pop());
        }
    }
}

/// Says which field the texts made from here on belong to.
#[inline(always)]
pub fn within(step: impl FnOnce() -> Rc<str>) -> Within {
    let follows = is_following();

    if follows {
        PATH.with_borrow_mut(|path| path.push(step()));
    }

    Within(follows)
}

/// Text that came from outside, read at the line that runs or handed over by astral.
pub struct Arrival<'a> {
    pub kind: &'static str,
    pub label: &'a str,
    pub field: Option<&'a str>,
    /// Whether it arrives because something happens, unlike text that is only read.
    pub happened: bool,
    /// What an addon had saved there itself.
    pub saved: Origin,
}

fn happening(operation: &Operation) -> u64 {
    match operation {
        Operation::Outside { happened: true, .. } => MOMENT.get(),
        _ => 0,
    }
}

/// A copy of `text` that remembers where it came from.
pub fn arrived(text: &Str, arrival: &Arrival) -> Str {
    let running = CALL
        .with_borrow(|call| call.as_ref().map(|call| call.running))
        .unwrap_or([None; MOST_PLACES]);
    let inputs: Vec<Input> = followed(arrival.saved, 0).into_iter().collect();
    let origin = write(
        Operation::Outside {
            kind: arrival.kind,
            label: arrival.label.into(),
            happened: arrival.happened,
        },
        &running,
        text,
        inputs.into(),
        arrival.field.map(Rc::from),
    );

    with_origin(text, origin)
}

fn with_origin(text: &Str, origin: Origin) -> Str {
    let copy = quiet(|| Str::copied(text, Str::marks(text)));
    Str::set_origin(&copy, origin);

    copy
}

/// Has the note of `text` say `name` for the call that made it, which the engine only knows as `was`.
pub fn renamed(text: &Str, was: &str, name: &str) -> Option<Str> {
    let mut note = note(Str::origin(text).id())?;

    if !matches!(&note.operation, Operation::Call(call) if **call == *was) {
        return None;
    }

    note.operation = Operation::Call(name.into());
    let id = NOTES.with_borrow_mut(|notes| notes.add(note));

    Some(with_origin(text, Origin::numbered(id)))
}
