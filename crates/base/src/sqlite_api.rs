use core::ffi::{c_char, c_int, c_void};
use std::ffi::CString;
use std::time::{Duration, Instant};

pub enum Sqlite3 {}

pub enum Statement3 {}

pub const OK: c_int = 0;
pub const ROW: c_int = 100;
const PRIMARY_CODE: c_int = 0xFF;
const CORRUPT: c_int = 11;
const CORRUPT_VIRTUAL_TABLE: c_int = 267;
const NOT_A_DATABASE: c_int = 26;
pub const DONE: c_int = 101;
pub const ERROR: c_int = 1;
pub const OPEN_READONLY: c_int = 0x0000_0001;
pub const OPEN_READWRITE: c_int = 0x0000_0002;
pub const OPEN_CREATE: c_int = 0x0000_0004;
pub const OPEN_URI: c_int = 0x0000_0040;
pub const OPEN_NOMUTEX: c_int = 0x0000_8000;
pub const OPEN_FULLMUTEX: c_int = 0x0001_0000;
pub const INTEGER: c_int = 1;
pub const FLOAT: c_int = 2;
pub const TEXT: c_int = 3;
pub const BLOB: c_int = 4;
pub const NULL: c_int = 5;
pub const DENY: c_int = 1;
pub const ACTION_CREATE_TABLE: c_int = 2;
pub const ACTION_CREATE_TEMP_TABLE: c_int = 4;
pub const ACTION_INSERT: c_int = 18;
pub const ACTION_READ: c_int = 20;
pub const ACTION_UPDATE: c_int = 23;
pub const ACTION_ALTER_TABLE: c_int = 26;
pub const ACTION_CREATE_VIRTUAL_TABLE: c_int = 29;
pub const ACTION_ATTACH: c_int = 24;
pub const ACTION_DETACH: c_int = 25;
pub const ACTION_FUNCTION: c_int = 31;

pub enum Bound<'a> {
    Null,
    Integer(i64),
    Float(f64),
    Text(&'a [u8]),
    Blob(&'a [u8]),
}

pub type Authorizer = unsafe extern "C" fn(
    *mut c_void,
    c_int,
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
) -> c_int;

type ProgressHandler = unsafe extern "C" fn(*mut c_void) -> c_int;

type Destructor = isize;
const TRANSIENT: Destructor = -1;

use libsqlite3_sys as _;

unsafe extern "C" {
    fn sqlite3_open_v2(
        path: *const c_char,
        database: *mut *mut Sqlite3,
        flags: c_int,
        vfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close(database: *mut Sqlite3) -> c_int;
    fn sqlite3_exec(
        database: *mut Sqlite3,
        sql: *const c_char,
        callback: *const c_void,
        argument: *mut c_void,
        error: *mut *mut c_char,
    ) -> c_int;
    fn sqlite3_busy_timeout(database: *mut Sqlite3, milliseconds: c_int) -> c_int;
    fn sqlite3_prepare_v2(
        database: *mut Sqlite3,
        sql: *const c_char,
        length: c_int,
        statement: *mut *mut Statement3,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_bind_text(
        statement: *mut Statement3,
        position: c_int,
        text: *const c_char,
        length: c_int,
        destructor: Destructor,
    ) -> c_int;
    fn sqlite3_bind_int64(statement: *mut Statement3, position: c_int, value: i64) -> c_int;
    fn sqlite3_bind_double(statement: *mut Statement3, position: c_int, value: f64) -> c_int;
    fn sqlite3_bind_null(statement: *mut Statement3, position: c_int) -> c_int;
    fn sqlite3_bind_blob(
        statement: *mut Statement3,
        position: c_int,
        data: *const c_void,
        length: c_int,
        destructor: Destructor,
    ) -> c_int;
    fn sqlite3_column_count(statement: *mut Statement3) -> c_int;
    fn sqlite3_column_type(statement: *mut Statement3, column: c_int) -> c_int;
    fn sqlite3_column_name(statement: *mut Statement3, column: c_int) -> *const c_char;
    fn sqlite3_column_double(statement: *mut Statement3, column: c_int) -> f64;
    fn sqlite3_changes(database: *mut Sqlite3) -> c_int;
    fn sqlite3_extended_errcode(database: *mut Sqlite3) -> c_int;
    fn sqlite3_errmsg(database: *mut Sqlite3) -> *const c_char;
    fn sqlite3_set_authorizer(
        database: *mut Sqlite3,
        callback: Option<Authorizer>,
        argument: *mut c_void,
    ) -> c_int;
    fn sqlite3_progress_handler(
        database: *mut Sqlite3,
        steps: c_int,
        callback: Option<ProgressHandler>,
        argument: *mut c_void,
    );
    fn sqlite3_limit(database: *mut Sqlite3, category: c_int, value: c_int) -> c_int;
    fn sqlite3_memory_used() -> i64;
    fn sqlite3_bind_parameter_count(statement: *mut Statement3) -> c_int;
    fn sqlite3_step(statement: *mut Statement3) -> c_int;
    fn sqlite3_finalize(statement: *mut Statement3) -> c_int;
    fn sqlite3_column_blob(statement: *mut Statement3, column: c_int) -> *const c_void;
    fn sqlite3_column_text(statement: *mut Statement3, column: c_int) -> *const u8;
    fn sqlite3_column_bytes(statement: *mut Statement3, column: c_int) -> c_int;
    fn sqlite3_column_int64(statement: *mut Statement3, column: c_int) -> i64;
}

const LIMIT_LENGTH: c_int = 0;
const LIMIT_PATTERN_LENGTH: c_int = 8;
const STEPS_PER_CHECK: c_int = 1000;
const GIVE_UP: c_int = 1;

#[derive(Clone, Copy)]
pub struct Allowance {
    pub time: Duration,
    pub memory: i64,
}

/// What a statement used up when SQLite gave up on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spent {
    Time,
    Memory,
}

struct Watch {
    deadline: Instant,
    most_memory: i64,
    spent: Option<Spent>,
}

unsafe extern "C" fn check(watch: *mut c_void) -> c_int {
    let watch = unsafe { &mut *watch.cast::<Watch>() };

    if Instant::now() >= watch.deadline {
        watch.spent = Some(Spent::Time);
    } else if unsafe { sqlite3_memory_used() } > watch.most_memory {
        watch.spent = Some(Spent::Memory);
    }

    if watch.spent.is_some() { GIVE_UP } else { OK }
}

pub struct Database(*mut Sqlite3);

unsafe impl Send for Database {}

unsafe impl Sync for Database {}

impl Database {
    pub fn open(path: &str, flags: c_int) -> Option<Database> {
        let path = CString::new(path).ok()?;
        let mut handle = core::ptr::null_mut();

        let status =
            unsafe { sqlite3_open_v2(path.as_ptr(), &mut handle, flags, core::ptr::null()) };

        if status != OK {
            unsafe { sqlite3_close(handle) };
            return None;
        }

        Some(Database(handle))
    }

    /// Keeps a write-ahead log that survives a crash of the app without waiting for the storage on every write.
    pub fn write_ahead(&self) {
        self.execute("PRAGMA journal_mode=WAL;PRAGMA synchronous=NORMAL");
    }

    pub fn execute(&self, sql: &str) -> bool {
        let Ok(sql) = CString::new(sql) else {
            return false;
        };

        unsafe {
            sqlite3_exec(
                self.0,
                sql.as_ptr(),
                core::ptr::null(),
                core::ptr::null_mut(),
                core::ptr::null_mut(),
            ) == OK
        }
    }

    pub fn busy_timeout(&self, milliseconds: c_int) {
        unsafe { sqlite3_busy_timeout(self.0, milliseconds) };
    }

    pub fn prepare(&self, sql: &str, values: &[&[u8]]) -> Statement {
        let mut statement = core::ptr::null_mut();

        let Ok(text) = CString::new(sql) else {
            return Statement(core::ptr::null_mut());
        };

        if unsafe {
            sqlite3_prepare_v2(
                self.0,
                text.as_ptr(),
                -1,
                &mut statement,
                core::ptr::null_mut(),
            )
        } != OK
        {
            return Statement(core::ptr::null_mut());
        }

        for (index, value) in values.iter().enumerate() {
            unsafe {
                sqlite3_bind_text(
                    statement,
                    index as c_int + 1,
                    value.as_ptr().cast(),
                    value.len() as c_int,
                    TRANSIENT,
                )
            };
        }

        Statement(statement)
    }
}

impl Database {
    pub fn prepare_bound(&self, sql: &str, values: &[Bound<'_>]) -> Result<Statement, String> {
        let mut statement = core::ptr::null_mut();
        let text = CString::new(sql).map_err(|_| "SQL contains a NUL byte".to_owned())?;
        let mut tail: *const c_char = core::ptr::null();

        if unsafe { sqlite3_prepare_v2(self.0, text.as_ptr(), -1, &mut statement, &mut tail) } != OK
            || statement.is_null()
        {
            unsafe { sqlite3_finalize(statement) };
            return Err(self.error());
        }

        let statement = Statement(statement);
        let rest = unsafe { std::ffi::CStr::from_ptr(tail) }.to_bytes();

        if rest
            .iter()
            .any(|byte| !byte.is_ascii_whitespace() && *byte != b';')
        {
            return Err("run one SQL statement per call".to_owned());
        }

        let wanted = statement.parameter_count();

        if values.len() > wanted {
            return Err(format!(
                "the statement takes {wanted} parameters, not {}",
                values.len()
            ));
        }

        for (index, value) in values.iter().enumerate() {
            if statement.bind(index as c_int + 1, value) != OK {
                return Err(self.error());
            }
        }

        Ok(statement)
    }

    pub fn changes(&self) -> i64 {
        i64::from(unsafe { sqlite3_changes(self.0) })
    }

    pub fn error(&self) -> String {
        let message = unsafe { sqlite3_errmsg(self.0) };

        if message.is_null() {
            return "SQLite failed".to_owned();
        }

        unsafe { std::ffi::CStr::from_ptr(message) }
            .to_string_lossy()
            .into_owned()
    }

    /// Whether the last statement failed because the file itself is damaged or is no database.
    pub fn says_damaged(&self) -> bool {
        let code = unsafe { sqlite3_extended_errcode(self.0) };

        code & PRIMARY_CODE == NOT_A_DATABASE
            || (code & PRIMARY_CODE == CORRUPT && code != CORRUPT_VIRTUAL_TABLE)
    }

    /// Sets the longest text or blob and the longest pattern a statement may use.
    pub fn limit_values(&self, longest_value: c_int, longest_pattern: c_int) {
        unsafe {
            sqlite3_limit(self.0, LIMIT_LENGTH, longest_value);
            sqlite3_limit(self.0, LIMIT_PATTERN_LENGTH, longest_pattern);
        }
    }

    /// Runs statements that SQLite gives up once they take longer or more memory than allowed.
    pub fn within<T>(&self, allowance: Allowance, work: impl FnOnce() -> T) -> (T, Option<Spent>) {
        let mut watch = Watch {
            deadline: Instant::now() + allowance.time,
            most_memory: unsafe { sqlite3_memory_used() }.saturating_add(allowance.memory),
            spent: None,
        };

        let watched: *mut Watch = &raw mut watch;

        unsafe { sqlite3_progress_handler(self.0, STEPS_PER_CHECK, Some(check), watched.cast()) };
        let result = work();
        unsafe { sqlite3_progress_handler(self.0, 0, None, core::ptr::null_mut()) };

        (result, unsafe { (*watched).spent })
    }

    pub fn set_authorizer(&self, callback: Authorizer) {
        unsafe { sqlite3_set_authorizer(self.0, Some(callback), core::ptr::null_mut()) };
    }
}

impl Drop for Database {
    fn drop(&mut self) {
        unsafe { sqlite3_close(self.0) };
    }
}

pub struct Statement(*mut Statement3);

impl Statement {
    pub fn step(&mut self) -> c_int {
        if self.0.is_null() {
            ERROR
        } else {
            unsafe { sqlite3_step(self.0) }
        }
    }

    pub fn blob(&self, column: c_int) -> Vec<u8> {
        let data = unsafe { sqlite3_column_blob(self.0, column) };
        let length = unsafe { sqlite3_column_bytes(self.0, column) };

        if data.is_null() || length <= 0 {
            return Vec::new();
        }

        unsafe { core::slice::from_raw_parts(data.cast::<u8>(), length as usize) }.to_vec()
    }

    pub fn text(&self, column: c_int) -> Vec<u8> {
        let data = unsafe { sqlite3_column_text(self.0, column) };
        let length = unsafe { sqlite3_column_bytes(self.0, column) };

        if data.is_null() || length <= 0 {
            return Vec::new();
        }

        unsafe { core::slice::from_raw_parts(data, length as usize) }.to_vec()
    }

    pub fn integer(&self, column: c_int) -> i64 {
        unsafe { sqlite3_column_int64(self.0, column) }
    }
}

impl Statement {
    fn parameter_count(&self) -> usize {
        usize::try_from(unsafe { sqlite3_bind_parameter_count(self.0) }).unwrap_or(0)
    }

    fn bind(&self, position: c_int, value: &Bound<'_>) -> c_int {
        unsafe {
            match value {
                Bound::Null => sqlite3_bind_null(self.0, position),
                Bound::Integer(number) => sqlite3_bind_int64(self.0, position, *number),
                Bound::Float(number) => sqlite3_bind_double(self.0, position, *number),
                Bound::Text(text) => sqlite3_bind_text(
                    self.0,
                    position,
                    text.as_ptr().cast(),
                    text.len() as c_int,
                    TRANSIENT,
                ),
                Bound::Blob(data) => sqlite3_bind_blob(
                    self.0,
                    position,
                    data.as_ptr().cast(),
                    data.len() as c_int,
                    TRANSIENT,
                ),
            }
        }
    }

    pub fn column_count(&self) -> c_int {
        unsafe { sqlite3_column_count(self.0) }
    }

    pub fn column_type(&self, column: c_int) -> c_int {
        unsafe { sqlite3_column_type(self.0, column) }
    }

    pub fn column_name(&self, column: c_int) -> String {
        let name = unsafe { sqlite3_column_name(self.0, column) };

        if name.is_null() {
            return String::new();
        }

        unsafe { std::ffi::CStr::from_ptr(name) }
            .to_string_lossy()
            .into_owned()
    }

    pub fn float(&self, column: c_int) -> f64 {
        unsafe { sqlite3_column_double(self.0, column) }
    }
}

impl Drop for Statement {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { sqlite3_finalize(self.0) };
        }
    }
}
