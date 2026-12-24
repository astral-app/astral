use std::borrow::Cow;
use std::cell::RefCell;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const MOST_FILES: usize = 64;
const DEEPEST: usize = 16;
const MOST_BYTES: u64 = 1 << 20;

/// Makes a file of the folder ready for the compiler, as its own source was before.
pub type Prepare = fn(&[u8]) -> Cow<'_, [u8]>;

#[derive(Clone)]
struct Folder {
    path: PathBuf,
    prepare: Prepare,
}

thread_local! {
    static FOLDER: RefCell<Option<Folder>> = const { RefCell::new(None) };
}

struct Restored(Option<Folder>);

impl Drop for Restored {
    fn drop(&mut self) {
        FOLDER.set(self.0.take());
    }
}

/// Compiles in `work` with the files of `folder` open to `$include`. Without it there are none.
pub fn from_folder<T>(folder: &Path, prepare: Prepare, work: impl FnOnce() -> T) -> T {
    let _restored = Restored(FOLDER.replace(Some(Folder {
        path: folder.to_owned(),
        prepare,
    })));

    work()
}

/// The files that one source includes, and how much more it may.
pub(crate) struct Includes {
    folder: Option<Folder>,
    open: Vec<PathBuf>,
    files_left: usize,
    bytes_left: u64,
}

impl Includes {
    pub(crate) fn new() -> Includes {
        Includes {
            folder: FOLDER.with_borrow(Clone::clone),
            open: Vec::new(),
            files_left: MOST_FILES,
            bytes_left: MOST_BYTES,
        }
    }

    /// Reads a file that stays open until `close`, so that it can't include itself.
    pub(crate) fn open(&mut self, name: &[u8]) -> Result<Vec<u8>, &'static str> {
        let Folder { path, prepare } = self
            .folder
            .clone()
            .ok_or("$include only works in the files of an addon")?;
        let file = inside(&path, name)?;

        if self.open.contains(&file) {
            return Err("this file includes itself");
        }

        if self.files_left == 0 || self.open.len() == DEEPEST {
            return Err("too many $include");
        }

        let bytes = read(&file, self.bytes_left)?;
        self.files_left -= 1;
        self.bytes_left -= bytes.len() as u64;
        self.open.push(file);
        Ok(prepare(&bytes).into_owned())
    }

    pub(crate) fn close(&mut self) {
        self.open.pop();
    }
}

fn inside(folder: &Path, name: &[u8]) -> Result<PathBuf, &'static str> {
    const OUTSIDE: &str = "$include only reads files in the addon's own folder";
    const MISSING: &str = "cannot open file for $include";

    let name = std::str::from_utf8(name).map_err(|_| MISSING)?;
    let name = Path::new(name);

    if !name
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err(OUTSIDE);
    }

    let folder = folder.canonicalize().map_err(|_| MISSING)?;
    let file = folder.join(name).canonicalize().map_err(|_| MISSING)?;

    if !file.starts_with(&folder) {
        return Err(OUTSIDE);
    }

    if !file.is_file() {
        return Err(MISSING);
    }

    Ok(file)
}

fn read(file: &Path, most: u64) -> Result<Vec<u8>, &'static str> {
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .and_then(|file| file.take(most + 1).read_to_end(&mut bytes))
        .map_err(|_| "cannot open file for $include")?;

    if bytes.len() as u64 > most {
        return Err("the included files are too large");
    }

    Ok(bytes)
}
