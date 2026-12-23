use core::ffi::{CStr, c_int, c_void};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};

use astral_base::crypto::{hex, sha256};

use crate::api::{self as lua, LuaState};
use crate::handle::Lua;

const DIRECTORY: &str = "bytecode";
const EXTENSION: &str = "luac";
const STAGING_EXTENSION: &str = "staging";
const MAX_FILES: usize = 512;
const KEPT_AFTER_PRUNE: usize = MAX_FILES / 2;
const KEEP_DEBUG_INFO: c_int = 0;
const PLUTO_VERSION: &str = astral_pluto::BYTECODE_VERSION;

static ROOT: OnceLock<PathBuf> = OnceLock::new();
type Pending = (PathBuf, Vec<u8>);

static WRITER: OnceLock<Mutex<Sender<Pending>>> = OnceLock::new();

pub fn configure(state: &Path) {
    let _ = ROOT.set(state.join(DIRECTORY));
}

pub fn file_for(source: &[u8], name: &CStr) -> Option<PathBuf> {
    let root = ROOT.get()?;
    let mut key = Vec::with_capacity(PLUTO_VERSION.len() + name.count_bytes() + source.len() + 2);
    key.extend_from_slice(PLUTO_VERSION.as_bytes());
    key.push(0);
    key.extend_from_slice(name.to_bytes());
    key.push(0);
    key.extend_from_slice(source);

    Some(root.join(format!("{}.{EXTENSION}", hex(&sha256(&key)))))
}

unsafe extern "C" fn collect(
    _: *mut LuaState,
    data: *const c_void,
    size: usize,
    into: *mut c_void,
) -> c_int {
    let into = unsafe { &mut *into.cast::<Vec<u8>>() };

    if !data.is_null() && size > 0 {
        into.extend_from_slice(unsafe { core::slice::from_raw_parts(data.cast::<u8>(), size) });
    }

    0
}

fn dumped(lua: &mut Lua) -> Vec<u8> {
    let mut bytecode = Vec::new();
    unsafe {
        lua::lua_dump(
            lua.as_ptr(),
            collect,
            (&mut bytecode as *mut Vec<u8>).cast(),
            KEEP_DEBUG_INFO,
        )
    };

    bytecode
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

pub fn load_source(lua: &mut Lua, source: &[u8], name: &CStr) -> c_int {
    let Some(file) = file_for(source, name) else {
        return lua.load(source, name, c"t");
    };

    if let Ok(bytecode) = fs::read(&file) {
        if lua.load(&bytecode, name, c"b") == lua::OK {
            return lua::OK;
        }

        lua.pop(1);
        let _ = fs::remove_file(&file);
    }

    let status = lua.load(source, name, c"t");

    if status == lua::OK {
        let bytecode = dumped(lua);

        if !bytecode.is_empty() {
            remember(file, bytecode);
        }
    }

    status
}
