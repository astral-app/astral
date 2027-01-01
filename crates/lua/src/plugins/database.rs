use core::ffi::{c_char, c_int, c_void};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::support::log::{WARNING, log};
use crate::support::sqlite_api::{self as sqlite, Allowance, Bound, Database, Spent};

pub const PAGE_SIZE: u64 = 4096;
pub const QUOTA: u64 = 16 << 20;
pub const MAX_ROWS: usize = 10_000;

/// How much text one query may return, counting column names.
pub const MAX_RESULT_BYTES: usize = 8 << 20;

const LONGEST_VALUE: c_int = 4 << 20;
const LONGEST_PATTERN: c_int = 512;

const ALLOWANCE: Allowance = Allowance {
    time: Duration::from_secs(2),
    memory: 64 << 20,
};

const ACTION_PRAGMA: c_int = 19;
const DAMAGED_SUFFIX: &str = ".damaged";
const HEADER: &[u8] = b"SQLite format 3\0";

/// What a failed statement says after the addon got a new database.
pub const STARTED_ANEW: &str =
    "the database was damaged, so it was set aside and the addon has a new, empty one";

const READ_ONLY_PRAGMAS: [&str; 7] = [
    "table_info",
    "table_list",
    "index_list",
    "index_info",
    "foreign_key_list",
    "user_version",
    "foreign_keys",
];

type Connections = HashMap<PathBuf, Arc<Mutex<Database>>>;

static OPEN: Mutex<Option<Connections>> = Mutex::new(None);

pub enum Cell {
    Null,
    Integer(i64),
    Float(f64),
    Text(Vec<u8>),
}

pub type Row = Vec<(String, Cell)>;

/// The tables a statement reads, writes to, and changes the shape of, in lower case.
#[derive(Default, Debug)]
pub struct Touched {
    pub read: BTreeSet<String>,
    pub written: BTreeSet<String>,
    pub altered: BTreeSet<String>,
}

thread_local! {
    static TOUCHED: RefCell<Touched> = RefCell::default();
}

/// The tables of the statements this thread ran since it last asked.
pub fn take_touched() -> Touched {
    TOUCHED.take()
}

fn touch(action: c_int, first: *const c_char, second: *const c_char) {
    let name = if action == sqlite::ACTION_ALTER_TABLE {
        second
    } else {
        first
    };

    let Some(table) = text_argument(name).map(str::to_lowercase) else {
        return;
    };

    TOUCHED.with_borrow_mut(|touched| {
        match action {
            sqlite::ACTION_READ => touched.read.insert(table),
            sqlite::ACTION_ALTER_TABLE => touched.altered.insert(table),
            sqlite::ACTION_INSERT
            | sqlite::ACTION_UPDATE
            | sqlite::ACTION_CREATE_TABLE
            | sqlite::ACTION_CREATE_TEMP_TABLE
            | sqlite::ACTION_CREATE_VIRTUAL_TABLE => touched.written.insert(table),
            _ => false,
        };
    });
}

fn text_argument<'a>(argument: *const c_char) -> Option<&'a str> {
    (!argument.is_null())
        .then(|| unsafe { std::ffi::CStr::from_ptr(argument) }.to_str().ok())
        .flatten()
}

unsafe extern "C" fn authorize(
    _: *mut c_void,
    action: c_int,
    first: *const c_char,
    second: *const c_char,
    _: *const c_char,
    _: *const c_char,
) -> c_int {
    touch(action, first, second);

    match action {
        sqlite::ACTION_ATTACH | sqlite::ACTION_DETACH => sqlite::DENY,
        sqlite::ACTION_FUNCTION if text_argument(second) == Some("load_extension") => sqlite::DENY,
        ACTION_PRAGMA => {
            let pragma = text_argument(first)
                .unwrap_or_default()
                .to_ascii_lowercase();
            let writes = !second.is_null();
            let allowed = READ_ONLY_PRAGMAS.contains(&pragma.as_str())
                && (!writes || pragma == "user_version" || pragma == "foreign_keys");

            if allowed { sqlite::OK } else { sqlite::DENY }
        }
        _ => sqlite::OK,
    }
}

pub fn path(root: &Path, plugin: &str) -> PathBuf {
    root.join(format!("{plugin}.sqlite"))
}

fn open_database(file: &Path) -> Result<Database, String> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }

    let database = Database::open(
        &file.to_string_lossy(),
        sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE | sqlite::OPEN_FULLMUTEX,
    )
    .ok_or("could not open the database")?;
    database.execute(&format!("PRAGMA page_size={PAGE_SIZE}"));
    database.write_ahead();
    database.execute(&format!(
        "PRAGMA foreign_keys=ON;PRAGMA max_page_count={}",
        QUOTA / PAGE_SIZE
    ));
    database.busy_timeout(2000);
    database.limit_values(LONGEST_VALUE, LONGEST_PATTERN);
    database.set_authorizer(authorize);

    Ok(database)
}

fn connection(file: &Path) -> Result<Arc<Mutex<Database>>, String> {
    let mut open = OPEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let connections = open.get_or_insert_with(HashMap::new);

    if let Some(existing) = connections.get(file) {
        return Ok(existing.clone());
    }

    let created = Arc::new(Mutex::new(open_database(file)?));
    connections.insert(file.to_path_buf(), created.clone());

    Ok(created)
}

fn cell(statement: &sqlite::Statement, column: c_int) -> Cell {
    match statement.column_type(column) {
        sqlite::INTEGER => Cell::Integer(statement.integer(column)),
        sqlite::FLOAT => Cell::Float(statement.float(column)),
        sqlite::TEXT => Cell::Text(statement.text(column)),
        sqlite::BLOB => Cell::Text(statement.blob(column)),
        _ => Cell::Null,
    }
}

fn spent_message(spent: Spent) -> String {
    match spent {
        Spent::Time => format!(
            "the statement took longer than {} seconds",
            ALLOWANCE.time.as_secs()
        ),
        Spent::Memory => format!(
            "the statement needed more than {} MiB of memory",
            ALLOWANCE.memory >> 20
        ),
    }
}

struct Failure {
    message: String,
    is_damaged: bool,
}

fn attempt<T>(file: &Path, work: impl Fn(&Database) -> Result<T, String>) -> Result<T, Failure> {
    let shared = connection(file).map_err(|message| Failure {
        message,
        is_damaged: false,
    })?;
    let database = shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (result, spent) = database.within(ALLOWANCE, || {
        work(&database).map_err(|message| (message, database.says_damaged()))
    });

    result.map_err(|(message, is_damaged)| Failure {
        message: spent.map_or(message, spent_message),
        is_damaged: is_damaged && spent.is_none(),
    })
}

/// Runs a statement. On a damaged file the addon gets a new one, and the statement runs there.
fn with_limits<T>(file: &Path, work: impl Fn(&Database) -> Result<T, String>) -> Result<T, String> {
    attempt(file, &work).or_else(|failure| {
        if !failure.is_damaged || is_whole(file) {
            return Err(failure.message);
        }

        set_aside(file)?;
        attempt(file, &work).map_err(|_| STARTED_ANEW.to_owned())
    })
}

fn beside(file: &Path, suffix: &str) -> PathBuf {
    PathBuf::from(format!("{}{suffix}", file.display()))
}

fn is_whole(file: &Path) -> bool {
    Database::open(&file.to_string_lossy(), sqlite::OPEN_READWRITE).is_some_and(|database| {
        let mut check = database.prepare("PRAGMA quick_check(1)", &[]);

        check.step() == sqlite::ROW && check.text(0) == b"ok"
    })
}

fn set_aside(file: &Path) -> Result<(), String> {
    close(file);
    std::fs::rename(file, beside(file, DAMAGED_SUFFIX)).map_err(|error| error.to_string())?;
    remove(file);
    log(
        WARNING,
        "plugin",
        &format!("Set aside the damaged database {}", file.display()),
    );

    Ok(())
}

/// The whole database as one file, also with what only its log holds so far.
pub fn copy(file: &Path) -> Option<Vec<u8>> {
    if !file.exists() {
        return None;
    }

    let copied = beside(file, ".copy");
    let _ = std::fs::remove_file(&copied);
    let target = copied.to_string_lossy().replace('\'', "\'\'");
    let is_copied = Database::open(&file.to_string_lossy(), sqlite::OPEN_READWRITE)
        .is_some_and(|database| database.execute(&format!("VACUUM INTO '{target}'")));
    let contents = is_copied.then(|| std::fs::read(&copied).ok()).flatten();
    let _ = std::fs::remove_file(&copied);

    contents
}

/// Puts another database in the place of an addon's. Answers false for what is no database or too large.
pub fn replace(file: &Path, contents: &[u8]) -> bool {
    if !contents.starts_with(HEADER) || contents.len() as u64 > QUOTA {
        return false;
    }

    let staged = beside(file, ".new");
    let is_written = file
        .parent()
        .is_some_and(|folder| std::fs::create_dir_all(folder).is_ok())
        && std::fs::write(&staged, contents).is_ok();

    if !is_written {
        let _ = std::fs::remove_file(&staged);

        return false;
    }

    remove(file);

    std::fs::rename(&staged, file).is_ok()
}

fn close(file: &Path) {
    OPEN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_mut()
        .map(|connections| connections.remove(file));
}

fn size(row: &Row) -> usize {
    row.iter()
        .map(|(name, cell)| {
            let text = match cell {
                Cell::Text(text) => text.len(),
                _ => 0,
            };

            size_of::<(String, Cell)>() + name.len() + text
        })
        .sum()
}

pub fn query(file: &Path, sql: &str, values: &[Bound<'_>]) -> Result<Vec<Row>, String> {
    with_limits(file, |database| rows(database, sql, values))
}

fn rows(database: &Database, sql: &str, values: &[Bound<'_>]) -> Result<Vec<Row>, String> {
    let mut statement = database.prepare_bound(sql, values)?;
    let columns: Vec<String> = (0..statement.column_count())
        .map(|column| statement.column_name(column))
        .collect();
    let mut rows = Vec::new();
    let mut bytes = 0;

    loop {
        match statement.step() {
            sqlite::ROW if rows.len() == MAX_ROWS => {
                return Err(format!("a query returns at most {MAX_ROWS} rows"));
            }
            sqlite::ROW => {
                let row: Row = columns
                    .iter()
                    .enumerate()
                    .map(|(column, name)| (name.clone(), cell(&statement, column as c_int)))
                    .collect();
                bytes += size(&row);

                if bytes > MAX_RESULT_BYTES {
                    return Err(format!(
                        "a query returns at most {} MiB",
                        MAX_RESULT_BYTES >> 20
                    ));
                }

                rows.push(row);
            }
            sqlite::DONE => return Ok(rows),
            _ => return Err(database.error()),
        }
    }
}

pub fn execute(file: &Path, sql: &str, values: &[Bound<'_>]) -> Result<i64, String> {
    with_limits(file, |database| {
        let mut statement = database.prepare_bound(sql, values)?;

        loop {
            match statement.step() {
                sqlite::ROW => {}
                sqlite::DONE => return Ok(database.changes()),
                _ => return Err(database.error()),
            }
        }
    })
}

pub fn remove(file: &Path) {
    close(file);

    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", file.display()));
    }
}

pub fn used(file: &Path) -> u64 {
    ["", "-wal"]
        .iter()
        .filter_map(|suffix| std::fs::metadata(format!("{}{suffix}", file.display())).ok())
        .map(|metadata| metadata.len())
        .sum()
}
