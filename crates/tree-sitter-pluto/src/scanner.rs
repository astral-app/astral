use core::ffi::{c_char, c_uint, c_void};

const BLOCK_COMMENT_START: u16 = 0;
const BLOCK_COMMENT_CONTENT: u16 = 1;
const BLOCK_COMMENT_END: u16 = 2;
const BLOCK_STRING_START: u16 = 3;
const BLOCK_STRING_CONTENT: u16 = 4;
const BLOCK_STRING_END: u16 = 5;
const SERIALIZED_LENGTH: c_uint = 2;

#[repr(C)]
pub struct Lexer {
    lookahead: i32,
    result_symbol: u16,
    advance: unsafe extern "C" fn(*mut Lexer, bool),
    mark_end: unsafe extern "C" fn(*mut Lexer),
    get_column: unsafe extern "C" fn(*mut Lexer) -> u32,
    is_at_included_range_start: unsafe extern "C" fn(*const Lexer) -> bool,
    eof: unsafe extern "C" fn(*const Lexer) -> bool,
    log: *const c_void,
}

#[derive(Default)]
struct Scanner {
    ending_char: u8,
    level_count: u8,
}

struct Scan<'a> {
    lexer: &'a mut Lexer,
}

impl Scan<'_> {
    fn lookahead(&self) -> i32 {
        self.lexer.lookahead
    }

    fn consume(&mut self) {
        unsafe { (self.lexer.advance)(self.lexer, false) };
    }

    fn skip(&mut self) {
        unsafe { (self.lexer.advance)(self.lexer, true) };
    }

    fn mark_end(&mut self) {
        unsafe { (self.lexer.mark_end)(self.lexer) };
    }

    fn result(&mut self, symbol: u16) -> bool {
        self.lexer.result_symbol = symbol;
        true
    }

    fn consume_char(&mut self, wanted: u8) -> bool {
        if self.lookahead() != i32::from(wanted) {
            return false;
        }

        self.consume();
        true
    }

    fn consume_and_count(&mut self, wanted: u8) -> u8 {
        let mut count = 0u8;

        while self.lookahead() == i32::from(wanted) {
            count = count.wrapping_add(1);
            self.consume();
        }

        count
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.lookahead(), 0x20 | 0x09..=0x0D) {
            self.skip();
        }
    }

    fn block_start(&mut self, scanner: &mut Scanner) -> bool {
        if self.consume_char(b'[') {
            let level = self.consume_and_count(b'=');

            if self.consume_char(b'[') {
                scanner.level_count = level;
                return true;
            }
        }

        false
    }

    fn block_end(&mut self, scanner: &Scanner) -> bool {
        if self.consume_char(b']') {
            let level = self.consume_and_count(b'=');

            if scanner.level_count == level && self.consume_char(b']') {
                return true;
            }
        }

        false
    }

    fn block_content(&mut self, scanner: &Scanner) -> bool {
        while self.lookahead() != 0 {
            if self.lookahead() == i32::from(b']') {
                self.mark_end();

                if self.block_end(scanner) {
                    return true;
                }
            } else {
                self.consume();
            }
        }

        false
    }

    fn comment_start(&mut self, scanner: &mut Scanner) -> bool {
        if self.consume_char(b'-') && self.consume_char(b'-') {
            self.mark_end();

            if self.block_start(scanner) {
                self.mark_end();
                return self.result(BLOCK_COMMENT_START);
            }
        }

        false
    }

    fn comment_content(&mut self, scanner: &mut Scanner) -> bool {
        if scanner.ending_char == 0 {
            return self.block_content(scanner) && self.result(BLOCK_COMMENT_CONTENT);
        }

        while self.lookahead() != 0 {
            if self.lookahead() == i32::from(scanner.ending_char) {
                *scanner = Scanner::default();
                return self.result(BLOCK_COMMENT_CONTENT);
            }

            self.consume();
        }

        false
    }

    fn scan(&mut self, scanner: &mut Scanner, valid: &[bool; 6]) -> bool {
        if valid[usize::from(BLOCK_STRING_END)] && self.block_end(scanner) {
            *scanner = Scanner::default();
            return self.result(BLOCK_STRING_END);
        }

        if valid[usize::from(BLOCK_STRING_CONTENT)] && self.block_content(scanner) {
            return self.result(BLOCK_STRING_CONTENT);
        }

        if valid[usize::from(BLOCK_COMMENT_END)]
            && scanner.ending_char == 0
            && self.block_end(scanner)
        {
            *scanner = Scanner::default();
            return self.result(BLOCK_COMMENT_END);
        }

        if valid[usize::from(BLOCK_COMMENT_CONTENT)] && self.comment_content(scanner) {
            return true;
        }

        self.skip_whitespace();

        if valid[usize::from(BLOCK_STRING_START)] && self.block_start(scanner) {
            return self.result(BLOCK_STRING_START);
        }

        valid[usize::from(BLOCK_COMMENT_START)] && self.comment_start(scanner)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tree_sitter_pluto_external_scanner_create() -> *mut c_void {
    Box::into_raw(Box::new(Scanner::default())).cast()
}

/// # Safety
///
/// `payload` must come from `tree_sitter_pluto_external_scanner_create` and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tree_sitter_pluto_external_scanner_destroy(payload: *mut c_void) {
    if !payload.is_null() {
        drop(unsafe { Box::from_raw(payload.cast::<Scanner>()) });
    }
}

/// # Safety
///
/// `payload` must be a live scanner and `buffer` must hold at least two bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tree_sitter_pluto_external_scanner_serialize(
    payload: *mut c_void,
    buffer: *mut c_char,
) -> c_uint {
    let scanner = unsafe { &*payload.cast::<Scanner>() };

    unsafe {
        *buffer = scanner.ending_char as c_char;
        *buffer.add(1) = scanner.level_count as c_char;
    }

    SERIALIZED_LENGTH
}

/// # Safety
///
/// `payload` must be a live scanner and `buffer` must hold `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tree_sitter_pluto_external_scanner_deserialize(
    payload: *mut c_void,
    buffer: *const c_char,
    length: c_uint,
) {
    let scanner = unsafe { &mut *payload.cast::<Scanner>() };

    if length == 0 {
        return;
    }

    scanner.ending_char = unsafe { *buffer } as u8;

    if length == 1 {
        return;
    }

    scanner.level_count = unsafe { *buffer.add(1) } as u8;
}

/// # Safety
///
/// `payload` must be a live scanner, `lexer` tree-sitter's lexer and `valid_symbols` six flags.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tree_sitter_pluto_external_scanner_scan(
    payload: *mut c_void,
    lexer: *mut Lexer,
    valid_symbols: *const bool,
) -> bool {
    let scanner = unsafe { &mut *payload.cast::<Scanner>() };
    let valid = unsafe { &*valid_symbols.cast::<[bool; 6]>() };
    let mut scan = Scan {
        lexer: unsafe { &mut *lexer },
    };

    scan.scan(scanner, valid)
}
