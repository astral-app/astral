use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};

use astral_base::crypto::{hex, sha256};

use crate::api::Mode;
use crate::handle::Lua;

const DIRECTORY: &str = "bytecode";
const EXTENSION: &str = "luac";
const STAGING_EXTENSION: &str = "staging";
const INCLUDE: &[u8] = b"include";
const MAX_FILES: usize = 512;
const KEPT_AFTER_PRUNE: usize = MAX_FILES / 2;
const PLUTO_VERSION: &str = astral_pluto::BYTECODE_VERSION;

static ROOT: OnceLock<PathBuf> = OnceLock::new();
type Pending = (PathBuf, Vec<u8>);

static WRITER: OnceLock<Mutex<Sender<Pending>>> = OnceLock::new();

pub fn configure(state: &Path) {
    let _ = ROOT.set(state.join(DIRECTORY));
}

pub fn file_for(source: &[u8], name: &str) -> Option<PathBuf> {
    let root = ROOT.get()?;
    let mut key = Vec::with_capacity(PLUTO_VERSION.len() + name.len() + source.len() + 2);
    key.extend_from_slice(PLUTO_VERSION.as_bytes());
    key.push(0);
    key.extend_from_slice(name.as_bytes());
    key.push(0);
    key.extend_from_slice(source);

    Some(root.join(format!("{}.{EXTENSION}", hex(&sha256(&key)))))
}

fn prune(root: &Path) {
    let Ok(listing) = fs::read_dir(root) else {
        return;
    };

    let mut files: Vec<(std::time::SystemTime, PathBuf)> = listing
        .flatten()
        .filter_map(|entry| {
            let modified = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .ok()?;
            Some((modified, entry.path()))
        })
        .collect();

    if files.len() <= MAX_FILES {
        return;
    }

    files.sort_unstable_by_key(|file| std::cmp::Reverse(file.0));

    for (_, path) in files.into_iter().skip(KEPT_AFTER_PRUNE) {
        let _ = fs::remove_file(path);
    }
}

fn write(file: &Path, bytecode: &[u8]) {
    let staging = file.with_extension(STAGING_EXTENSION);

    if fs::write(&staging, bytecode).is_ok() && fs::rename(&staging, file).is_err() {
        let _ = fs::remove_file(&staging);
    }
}

fn start_writer(root: PathBuf) -> Mutex<Sender<Pending>> {
    let (sender, receiver) = mpsc::channel::<Pending>();
    let _ = astral_base::thread_priority::spawn(
        "astral-bytecode-cache",
        astral_base::thread_priority::Priority::Background,
        move || {
            let _ = fs::create_dir_all(&root);
            prune(&root);

            for (file, bytecode) in receiver {
                write(&file, &bytecode);
            }
        },
    );

    Mutex::new(sender)
}

fn remember(file: PathBuf, bytecode: Vec<u8>) {
    let Some(root) = ROOT.get() else {
        return;
    };

    let writer = WRITER.get_or_init(|| start_writer(root.clone()));
    let sender = writer
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _ = sender.send((file, bytecode));
}

/// Whether the source may read other files, which can change while it stays the same.
fn may_include(source: &[u8]) -> bool {
    source.windows(INCLUDE.len()).any(|part| part == INCLUDE)
}

pub fn load_source(lua: &mut Lua, source: &[u8], name: &str) -> bool {
    let Some(file) = file_for(source, name).filter(|_| !may_include(source)) else {
        return lua.load(source, name, Mode::Text);
    };

    if let Ok(bytecode) = fs::read(&file) {
        if lua.load(&bytecode, name, Mode::Bytecode) {
            return true;
        }

        lua.pop(1);
        let _ = fs::remove_file(&file);
    }

    if !lua.load(source, name, Mode::Text) {
        return false;
    }

    if let Some(bytecode) = lua.dump(false) {
        remember(file, bytecode);
    }

    true
}
