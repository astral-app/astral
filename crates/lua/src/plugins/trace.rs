use core::ffi::{c_char, c_int};

#[cfg(unix)]
use std::ffi::CString;

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::support::bridge::{AstralRustString, bytes, path};

#[cfg(unix)]
use crate::support::os::OsStrExt;

#[cfg(unix)]
const FILE: &str = "plugin-trace";

const MAGIC: [u8; 8] = *b"astrltr4";
const MAGIC_WITHOUT_VERSIONS: [u8; 8] = *b"astrltr3";
const MAX_DEPTH: usize = 16;

#[repr(C)]
struct Record {
    magic: [u8; 8],
    started: i64,
    active: [u8; 128],
    last: [u8; 128],
    stage: [u8; 64],
    running: [u8; 3768],
    away: [u8; 8],
    environment: [u8; 4096],
    versions: [u8; 8192],
}

const _: () = assert!(core::mem::size_of::<Record>() == 16400);

/// What an earlier session ran, as it was saved while it ran. An empty environment was never saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionVersions {
    pub started: i64,
    pub environment: String,
    pub plugins: Vec<String>,
}

#[derive(Clone)]
struct Previous {
    started: i64,
    active: Vec<u8>,
    last: Vec<u8>,
    stage: Vec<u8>,
    running: Vec<Vec<u8>>,
    away: bool,
}

struct Trace {
    record: *mut Record,
    started: i64,
    previous: Option<Previous>,
    previous_versions: Option<SessionVersions>,
    versions: BTreeMap<String, String>,
    stack: Vec<(Vec<u8>, Vec<u8>)>,
    depth: usize,
}

unsafe impl Send for Trace {}

static TRACE: Mutex<Trace> = Mutex::new(Trace {
    record: core::ptr::null_mut(),
    started: 0,
    previous: None,
    previous_versions: None,
    versions: BTreeMap::new(),
    stack: Vec::new(),
    depth: 0,
});

#[repr(C)]
pub struct AstralPreviousSession {
    pub started: i64,
    pub active: AstralRustString,
    pub last: AstralRustString,
    pub stage: AstralRustString,
    pub running: AstralRustString,
    pub away: c_int,
}

fn identifier_character(character: u8) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, b'.' | b'-' | b'_')
}

fn until_nul(value: &[u8]) -> &[u8] {
    &value[..value
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(value.len())]
}

fn field(value: &[u8]) -> Vec<u8> {
    let text = until_nul(value);

    if text
        .iter()
        .all(|character| identifier_character(*character))
    {
        text.to_vec()
    } else {
        Vec::new()
    }
}

fn stage_character(character: u8) -> bool {
    identifier_character(character) || character == b' '
}

fn stage_field(value: &[u8]) -> Vec<u8> {
    let text = until_nul(value);

    if text.iter().all(|character| stage_character(*character)) {
        text.to_vec()
    } else {
        Vec::new()
    }
}

fn version_character(character: u8) -> bool {
    identifier_character(character) || matches!(character, b'@' | b'+' | b'~')
}

fn list(value: &[u8], allowed: fn(u8) -> bool) -> Vec<Vec<u8>> {
    let text = until_nul(value);

    if !text
        .iter()
        .all(|character| *character == b',' || allowed(*character))
    {
        return Vec::new();
    }

    text.split(|byte| *byte == b',')
        .filter(|part| !part.is_empty())
        .map(<[u8]>::to_vec)
        .collect()
}

fn put(destination: &mut [u8], value: &[u8]) {
    let length = value.len().min(destination.len() - 1);
    destination[..length].copy_from_slice(&value[..length]);
    destination[length..].fill(0);
}

/// Joins what fits, leaving out the rest instead of cutting an entry short.
fn joined<'a>(entries: impl Iterator<Item = &'a [u8]>, limit: usize) -> Vec<u8> {
    let mut joined = Vec::new();

    for entry in entries.filter(|entry| !entry.is_empty()) {
        if joined.len() + entry.len() + 1 >= limit {
            break;
        }

        if !joined.is_empty() {
            joined.push(b',');
        }

        joined.extend_from_slice(entry);
    }

    joined
}

fn read_versions(record: &Record) -> Option<SessionVersions> {
    if record.magic != MAGIC {
        return None;
    }

    Some(SessionVersions {
        started: record.started,
        environment: String::from_utf8(until_nul(&record.environment).to_vec()).unwrap_or_default(),
        plugins: list(&record.versions, version_character)
            .into_iter()
            .filter_map(|entry| String::from_utf8(entry).ok())
            .collect(),
    })
}

fn read(record: &Record) -> Option<Previous> {
    if ![MAGIC, MAGIC_WITHOUT_VERSIONS].contains(&record.magic) {
        return None;
    }

    let session = Previous {
        started: record.started,
        active: field(&record.active),
        last: field(&record.last),
        stage: stage_field(&record.stage),
        running: list(&record.running, identifier_character),
        away: record.away[0] != 0,
    };

    (!session.active.is_empty() || !session.last.is_empty() || !session.running.is_empty())
        .then_some(session)
}

fn lock() -> std::sync::MutexGuard<'static, Trace> {
    TRACE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn give(previous: Option<Previous>, into: *mut AstralPreviousSession) -> c_int {
    let Some(previous) = previous else { return 0 };

    if let Some(into) = unsafe { into.as_mut() } {
        *into = AstralPreviousSession {
            started: previous.started,
            active: AstralRustString::new(previous.active),
            last: AstralRustString::new(previous.last),
            stage: AstralRustString::new(previous.stage),
            running: AstralRustString::list(&previous.running),
            away: c_int::from(previous.away),
        };
    }

    1
}

#[cfg(unix)]
fn reserve(descriptor: libc::c_int, size: usize) -> bool {
    let mut existing = vec![0u8; size];
    let read = unsafe { libc::pread(descriptor, existing.as_mut_ptr().cast(), size, 0) };
    let kept = usize::try_from(read).unwrap_or(0);
    existing[kept..].fill(0);
    let written = unsafe { libc::pwrite(descriptor, existing.as_ptr().cast(), size, 0) };
    usize::try_from(written).is_ok_and(|written| written == size)
        && unsafe { libc::ftruncate(descriptor, size as libc::off_t) } == 0
}

#[cfg(not(unix))]
fn map(_directory: &std::path::Path) -> Option<*mut Record> {
    None
}

#[cfg(unix)]
fn map(directory: &std::path::Path) -> Option<*mut Record> {
    let file = CString::new(directory.join(FILE).as_os_str().as_bytes()).ok()?;

    let descriptor = unsafe {
        libc::open(
            file.as_ptr(),
            libc::O_RDWR | libc::O_CREAT | libc::O_CLOEXEC,
            0o600,
        )
    };

    if descriptor < 0 {
        return None;
    }

    let size = core::mem::size_of::<Record>();

    if !reserve(descriptor, size) {
        unsafe { libc::close(descriptor) };
        return None;
    }

    let mapped = unsafe {
        libc::mmap(
            core::ptr::null_mut(),
            size,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            descriptor,
            0,
        )
    };

    unsafe { libc::close(descriptor) };
    (mapped != libc::MAP_FAILED).then_some(mapped.cast())
}

pub unsafe fn astral_trace_open(
    directory: *const c_char,
    length: usize,
    now: i64,
    into: *mut AstralPreviousSession,
) -> c_int {
    let mut trace = lock();

    if !trace.record.is_null() {
        return give(trace.previous.clone(), into);
    }

    let Some(record) = map(path(directory, length)) else {
        return 0;
    };

    trace.record = record;
    let mapped = unsafe { &mut *record };
    trace.previous = read(mapped);
    trace.previous_versions = read_versions(mapped);
    trace.versions.clear();
    trace.started = now;
    unsafe { core::ptr::write_bytes(record, 0, 1) };
    mapped.magic = MAGIC;
    mapped.started = now;
    trace.depth = 0;
    give(trace.previous.clone(), into)
}

pub unsafe fn astral_trace_previous(into: *mut AstralPreviousSession) -> c_int {
    give(lock().previous.clone(), into)
}

pub unsafe fn astral_trace_enter(plugin: *const c_char, length: usize) {
    unsafe { astral_trace_enter_stage(plugin, length, core::ptr::null(), 0) };
}

pub unsafe fn astral_trace_enter_stage(
    plugin: *const c_char,
    length: usize,
    stage: *const c_char,
    stage_length: usize,
) {
    let plugin = bytes(plugin, length);

    let stage = if stage.is_null() {
        &[][..]
    } else {
        bytes(stage, stage_length)
    };

    let mut trace = lock();
    let depth = trace.depth;

    if depth < MAX_DEPTH {
        trace.stack.resize(depth, (Vec::new(), Vec::new()));
        trace.stack.push((plugin.to_vec(), stage.to_vec()));
    }

    trace.depth += 1;

    if let Some(record) = unsafe { trace.record.as_mut() } {
        put(&mut record.active, plugin);
        put(&mut record.last, plugin);
        put(&mut record.stage, stage);
    }
}

pub fn astral_trace_leave() {
    let mut trace = lock();

    if trace.depth == 0 {
        return;
    }

    trace.depth -= 1;
    let depth = trace.depth;

    let (outer, outer_stage) = if depth > 0 && depth <= MAX_DEPTH {
        trace.stack.get(depth - 1).cloned().unwrap_or_default()
    } else {
        (Vec::new(), Vec::new())
    };

    if let Some(record) = unsafe { trace.record.as_mut() } {
        put(&mut record.active, &outer);
        put(&mut record.stage, &outer_stage);
    }
}

pub fn set_away(away: bool) {
    if let Some(record) = unsafe { lock().record.as_mut() } {
        record.away[0] = u8::from(away);
    }
}

pub unsafe fn astral_trace_set_running(plugins: *const c_char, length: usize) {
    let trace = lock();

    let Some(record) = (unsafe { trace.record.as_mut() }) else {
        return;
    };

    let running = joined(
        bytes(plugins, length).split(|byte| *byte == 0),
        record.running.len(),
    );
    put(&mut record.running, &running);
}

/// When this session began, or 0 before it did.
pub fn session_started() -> i64 {
    lock().started
}

pub fn previous_versions() -> Option<SessionVersions> {
    lock().previous_versions.clone()
}

/// Saves what astral and Discord run as, for a report the next session makes about this one.
pub fn note_environment(environment: &str) {
    if let Some(record) = unsafe { lock().record.as_mut() } {
        let fits = environment.len() < record.environment.len();
        let saved = if fits { environment.as_bytes() } else { &[] };
        put(&mut record.environment, saved);
    }
}

/// Saves the version of an addon before any of its code runs.
pub fn note_version(plugin: &str, version: &str) {
    let mut trace = lock();

    if trace
        .versions
        .get(plugin)
        .is_some_and(|known| known == version)
    {
        return;
    }

    trace.versions.insert(plugin.to_owned(), version.to_owned());

    let entries: Vec<Vec<u8>> = trace
        .versions
        .iter()
        .map(|(plugin, version)| format!("{plugin}@{version}").into_bytes())
        .filter(|entry| entry.iter().all(|character| version_character(*character)))
        .collect();

    if let Some(record) = unsafe { trace.record.as_mut() } {
        let versions = joined(entries.iter().map(Vec::as_slice), record.versions.len());
        put(&mut record.versions, &versions);
    }
}

pub fn astral_trace_close() {
    let mut trace = lock();

    #[cfg(unix)]
    if !trace.record.is_null() {
        unsafe { libc::munmap(trace.record.cast(), core::mem::size_of::<Record>()) };
    }

    trace.record = core::ptr::null_mut();
    trace.previous = None;
    trace.previous_versions = None;
    trace.started = 0;
    trace.depth = 0;
}
