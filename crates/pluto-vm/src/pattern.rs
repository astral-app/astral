mod examples;

pub use examples::{Examples, examples};

use crate::meter::{Meter, StepLimit};
use crate::vm::Error;

const MAX_CAPTURES: usize = 32;
const MAX_DEPTH: usize = 200;
const CLASS_BYTES_PER_STEP: usize = 16;
const MAX_UNMETERED_STEPS: usize = 1_000_000;
const ESCAPE: u8 = b'%';

#[derive(Clone, Copy)]
pub enum Capture {
    Span(usize, usize),
    Position(usize),
}

/// What it takes to try one item of a pattern, which grows with a long list of characters.
fn item_steps(at: usize, end: usize) -> usize {
    1 + (end - at) / CLASS_BYTES_PER_STEP
}

pub struct Matcher<'a> {
    source: &'a [u8],
    pattern: &'a [u8],
    depth: usize,
    level: usize,
    starts: [usize; MAX_CAPTURES],
    lengths: [isize; MAX_CAPTURES],
    first: First,
    tail: Option<usize>,
}

/// What the first byte of every match has to be.
#[derive(Clone, Copy)]
enum First {
    Anything,
    Byte(u8),
    Item {
        at: usize,
        end: usize,
    },
    /// The whole pattern is one repeated item up to the end of the text.
    Tail {
        end: usize,
    },
}

const UNFINISHED: isize = -1;
const POSITION: isize = -2;

impl<'a> Matcher<'a> {
    pub fn new(source: &'a [u8], pattern: &'a [u8]) -> Matcher<'a> {
        let mut matcher = Matcher {
            source,
            pattern,
            depth: 0,
            level: 0,
            starts: [0; MAX_CAPTURES],
            lengths: [0; MAX_CAPTURES],
            first: First::Anything,
            tail: None,
        };

        matcher.first = matcher.find_first();
        matcher
    }

    fn find_first(&self) -> First {
        let is_item = match self.pattern {
            [] | [b'(' | b')', ..] => false,
            [ESCAPE, kind, ..] => !matches!(kind, b'b' | b'f' | b'0'..=b'9'),
            _ => true,
        };

        if is_item
            && let Ok(end) = self.class_end(0)
            && matches!(self.pattern.get(end..), Some(b"+$" | b"*$"))
        {
            return First::Tail { end };
        }

        let mut at = 0;

        while self.pattern.get(at) == Some(&b'(') {
            at += 1;

            if self.pattern.get(at) == Some(&b')') {
                at += 1;
            }
        }

        let Some(&byte) = self.pattern.get(at) else {
            return First::Anything;
        };

        let next = self.pattern.get(at + 1).copied();

        if byte == b')' || (byte == b'$' && next.is_none()) {
            return First::Anything;
        }

        if byte == ESCAPE && next.is_some_and(|next| matches!(next, b'b' | b'f' | b'0'..=b'9')) {
            return First::Anything;
        }

        let Ok(end) = self.class_end(at) else {
            return First::Anything;
        };

        if matches!(self.pattern.get(end), Some(b'*' | b'?' | b'-')) {
            return First::Anything;
        }

        match byte {
            b'.' | b'[' | ESCAPE => First::Item { at, end },
            literal => First::Byte(literal),
        }
    }

    /// The next place from `at` on where a match can start. Every place before it fails.
    pub fn candidate(&mut self, meter: &mut impl Meter, at: usize) -> Result<Option<usize>, Error> {
        let Some(rest) = self.source.get(at..) else {
            return Ok(None);
        };

        match self.first {
            First::Anything => Ok(Some(at)),
            First::Byte(byte) => {
                let found = memchr::memchr(byte, rest).map(|offset| at + offset);
                meter.charge_bytes(found.unwrap_or(self.source.len()) - at)?;
                Ok(found)
            }
            First::Item { at: item, end } => self.next_single(meter, at, item, end),
            First::Tail { end } => {
                let start = at.max(self.tail_start(meter, 0, end)?);
                let is_optional = self.pattern[end] == b'*';
                Ok((is_optional || start < self.source.len()).then_some(start))
            }
        }
    }

    fn next_single(
        &self,
        meter: &mut impl Meter,
        from: usize,
        item: usize,
        end: usize,
    ) -> Result<Option<usize>, Error> {
        let steps = item_steps(item, end);

        for at in from..self.source.len() {
            meter.charge(steps)?;

            if self.single_match(at, item, end) {
                return Ok(Some(at));
            }
        }

        Ok(None)
    }

    /// Where the run of one item that reaches the end of the text starts. It is read from the back
    /// once, so text that ends with something else costs nothing.
    fn tail_start(
        &mut self,
        meter: &mut impl Meter,
        pattern_at: usize,
        end: usize,
    ) -> Result<usize, Error> {
        if let Some(start) = self.tail {
            return Ok(start);
        }

        let steps = item_steps(pattern_at, end);
        let mut start = self.source.len();

        while start > 0 && self.single_match(start - 1, pattern_at, end) {
            meter.charge(steps)?;
            start -= 1;
        }

        self.tail = Some(start);
        Ok(start)
    }

    pub fn reset(&mut self) {
        self.level = 0;
        self.depth = 0;
    }

    pub fn captures(
        &self,
        start: usize,
        end: usize,
        whole_if_none: bool,
    ) -> Result<Vec<Capture>, Error> {
        if self.level == 0 && whole_if_none {
            return Ok(vec![Capture::Span(start, end)]);
        }

        (0..self.level)
            .map(|index| match self.lengths[index] {
                UNFINISHED => Err(Error::message("unfinished capture")),
                POSITION => Ok(Capture::Position(self.starts[index] + 1)),
                length => Ok(Capture::Span(
                    self.starts[index],
                    self.starts[index] + length as usize,
                )),
            })
            .collect()
    }

    fn class_end(&self, mut at: usize) -> Result<usize, Error> {
        let byte = self.pattern[at];
        at += 1;

        if byte == ESCAPE {
            if at >= self.pattern.len() {
                return Err(Error::message("malformed pattern (ends with '%')"));
            }

            return Ok(at + 1);
        }

        if byte == b'[' {
            if self.pattern.get(at) == Some(&b'^') {
                at += 1;
            }

            loop {
                if at >= self.pattern.len() {
                    return Err(Error::message("malformed pattern (missing ']')"));
                }

                let current = self.pattern[at];
                at += 1;

                if current == ESCAPE && at < self.pattern.len() {
                    at += 1;
                }

                if self.pattern.get(at) == Some(&b']') {
                    return Ok(at + 1);
                }

                if at >= self.pattern.len() {
                    return Err(Error::message("malformed pattern (missing ']')"));
                }
            }
        }

        Ok(at)
    }

    fn check(&self) -> Result<(), Error> {
        let mut captures: Vec<bool> = Vec::new();
        let mut at = 0;

        while let Some(&byte) = self.pattern.get(at) {
            let next = self.pattern.get(at + 1).copied();

            at = match (byte, next) {
                (b'(', _) => {
                    if captures.len() >= MAX_CAPTURES {
                        return Err(Error::message("too many captures"));
                    }

                    captures.push(next == Some(b')'));
                    at + 1 + usize::from(next == Some(b')'))
                }
                (b')', _) => {
                    let open = captures
                        .iter_mut()
                        .rev()
                        .find(|is_closed| !**is_closed)
                        .ok_or_else(|| Error::message("invalid pattern capture"))?;
                    *open = true;
                    at + 1
                }
                (ESCAPE, Some(b'b')) => {
                    if at + 3 >= self.pattern.len() {
                        return Err(Error::message(
                            "malformed pattern (missing arguments to '%b')",
                        ));
                    }

                    at + 4
                }
                (ESCAPE, Some(b'f')) => {
                    if self.pattern.get(at + 2) != Some(&b'[') {
                        return Err(Error::message("missing '[' after '%f' in pattern"));
                    }

                    self.class_end(at + 2)?
                }
                (ESCAPE, Some(digit)) if digit.is_ascii_digit() => {
                    let index = usize::from(digit - b'0');

                    if index == 0 || captures.get(index - 1) != Some(&true) {
                        return Err(Error::message(format!("invalid capture index %{index}")));
                    }

                    at + 2
                }
                _ => {
                    let end = self.class_end(at)?;
                    let is_repeated =
                        matches!(self.pattern.get(end), Some(b'?' | b'+' | b'*' | b'-'));
                    end + usize::from(is_repeated)
                }
            };
        }

        if captures.contains(&false) {
            return Err(Error::message("unfinished capture"));
        }

        Ok(())
    }

    fn single_match(&self, at: usize, pattern_at: usize, end: usize) -> bool {
        let Some(&byte) = self.source.get(at) else {
            return false;
        };

        match self.pattern[pattern_at] {
            b'.' => true,
            ESCAPE => class_matches(byte, self.pattern[pattern_at + 1]),
            b'[' => self.set_matches(byte, pattern_at, end - 1),
            literal => literal == byte,
        }
    }

    fn set_matches(&self, byte: u8, mut at: usize, end: usize) -> bool {
        let mut negate = false;
        at += 1;

        if self.pattern[at] == b'^' {
            negate = true;
            at += 1;
        }

        while at < end {
            let current = self.pattern[at];

            if current == ESCAPE {
                at += 1;

                if class_matches(byte, self.pattern[at]) {
                    return !negate;
                }

                at += 1;
            } else if self.pattern.get(at + 1) == Some(&b'-') && at + 2 < end {
                if current <= byte && byte <= self.pattern[at + 2] {
                    return !negate;
                }

                at += 3;
            } else {
                if current == byte {
                    return !negate;
                }

                at += 1;
            }
        }

        negate
    }

    pub fn do_match(
        &mut self,
        meter: &mut impl Meter,
        mut at: usize,
        mut pattern_at: usize,
    ) -> Result<Option<usize>, Error> {
        self.depth += 1;

        if self.depth > MAX_DEPTH {
            return Err(Error::message("pattern too complex"));
        }

        let result = loop {
            meter.charge(1)?;

            if pattern_at >= self.pattern.len() {
                break Some(at);
            }

            match self.pattern[pattern_at] {
                b'(' => {
                    break if self.pattern.get(pattern_at + 1) == Some(&b')') {
                        self.start_capture(meter, at, pattern_at + 2, POSITION)?
                    } else {
                        self.start_capture(meter, at, pattern_at + 1, UNFINISHED)?
                    };
                }
                b')' => break self.end_capture(meter, at, pattern_at + 1)?,
                b'$' if pattern_at + 1 == self.pattern.len() => {
                    break if at == self.source.len() {
                        Some(at)
                    } else {
                        None
                    };
                }
                ESCAPE if self.pattern.get(pattern_at + 1) == Some(&b'b') => {
                    match self.balance(meter, at, pattern_at + 2)? {
                        Some(next) => {
                            at = next;
                            pattern_at += 4;
                            continue;
                        }
                        None => break None,
                    }
                }
                ESCAPE if self.pattern.get(pattern_at + 1) == Some(&b'f') => {
                    pattern_at += 2;

                    if self.pattern.get(pattern_at) != Some(&b'[') {
                        return Err(Error::message("missing '[' after '%f' in pattern"));
                    }

                    let end = self.class_end(pattern_at)?;
                    let previous = if at == 0 { 0 } else { self.source[at - 1] };
                    let current = self.source.get(at).copied().unwrap_or(0);

                    if !self.set_matches(previous, pattern_at, end - 1)
                        && self.set_matches(current, pattern_at, end - 1)
                    {
                        pattern_at = end;
                        continue;
                    }

                    break None;
                }
                ESCAPE
                    if self
                        .pattern
                        .get(pattern_at + 1)
                        .is_some_and(u8::is_ascii_digit) =>
                {
                    match self.match_capture(meter, at, self.pattern[pattern_at + 1])? {
                        Some(next) => {
                            at = next;
                            pattern_at += 2;
                            continue;
                        }
                        None => break None,
                    }
                }
                _ => {
                    let end = self.class_end(pattern_at)?;
                    meter.charge(item_steps(pattern_at, end))?;
                    let matched = self.single_match(at, pattern_at, end);

                    match self.pattern.get(end) {
                        Some(b'?') => {
                            if matched
                                && let Some(result) = self.do_match(meter, at + 1, end + 1)?
                            {
                                break Some(result);
                            }

                            pattern_at = end + 1;
                            continue;
                        }
                        Some(b'+') => {
                            break if matched {
                                self.max_expand(meter, at + 1, pattern_at, end)?
                            } else {
                                None
                            };
                        }
                        Some(b'*') => break self.max_expand(meter, at, pattern_at, end)?,
                        Some(b'-') => break self.min_expand(meter, at, pattern_at, end)?,
                        _ => {
                            if !matched {
                                break None;
                            }

                            at += 1;
                            pattern_at = end;
                            continue;
                        }
                    }
                }
            }
        };

        self.depth -= 1;
        Ok(result)
    }

    fn max_expand(
        &mut self,
        meter: &mut impl Meter,
        at: usize,
        pattern_at: usize,
        end: usize,
    ) -> Result<Option<usize>, Error> {
        if self.pattern.get(end + 1..) == Some(b"$") {
            let reaches_end = at >= self.tail_start(meter, pattern_at, end)?;
            return Ok(reaches_end.then_some(self.source.len()));
        }

        let steps = item_steps(pattern_at, end);
        let mut count = 0;

        while self.single_match(at + count, pattern_at, end) {
            meter.charge(steps)?;
            count += 1;
        }

        loop {
            if let Some(result) = self.do_match(meter, at + count, end + 1)? {
                return Ok(Some(result));
            }

            if count == 0 {
                return Ok(None);
            }

            count -= 1;
        }
    }

    fn min_expand(
        &mut self,
        meter: &mut impl Meter,
        mut at: usize,
        pattern_at: usize,
        end: usize,
    ) -> Result<Option<usize>, Error> {
        loop {
            if let Some(result) = self.do_match(meter, at, end + 1)? {
                return Ok(Some(result));
            }

            if self.single_match(at, pattern_at, end) {
                at += 1;
            } else {
                return Ok(None);
            }
        }
    }

    fn start_capture(
        &mut self,
        meter: &mut impl Meter,
        at: usize,
        pattern_at: usize,
        kind: isize,
    ) -> Result<Option<usize>, Error> {
        if self.level >= MAX_CAPTURES {
            return Err(Error::message("too many captures"));
        }

        self.starts[self.level] = at;
        self.lengths[self.level] = kind;
        self.level += 1;
        let result = self.do_match(meter, at, pattern_at)?;

        if result.is_none() {
            self.level -= 1;
        }

        Ok(result)
    }

    fn end_capture(
        &mut self,
        meter: &mut impl Meter,
        at: usize,
        pattern_at: usize,
    ) -> Result<Option<usize>, Error> {
        let open = (0..self.level)
            .rev()
            .find(|index| self.lengths[*index] == UNFINISHED)
            .ok_or_else(|| Error::message("invalid pattern capture"))?;
        self.lengths[open] = (at - self.starts[open]) as isize;
        let result = self.do_match(meter, at, pattern_at)?;

        if result.is_none() {
            self.lengths[open] = UNFINISHED;
        }

        Ok(result)
    }

    fn balance(
        &self,
        meter: &mut impl Meter,
        at: usize,
        pattern_at: usize,
    ) -> Result<Option<usize>, Error> {
        if pattern_at + 1 >= self.pattern.len() {
            return Err(Error::message(
                "malformed pattern (missing arguments to '%b')",
            ));
        }

        if self.source.get(at) != Some(&self.pattern[pattern_at]) {
            return Ok(None);
        }

        let (open, close) = (self.pattern[pattern_at], self.pattern[pattern_at + 1]);
        let mut depth = 1;
        let mut cursor = at + 1;

        while cursor < self.source.len() {
            let byte = self.source[cursor];

            if byte == close {
                depth -= 1;

                if depth == 0 {
                    meter.charge(cursor - at)?;
                    return Ok(Some(cursor + 1));
                }
            } else if byte == open {
                depth += 1;
            }

            cursor += 1;
        }

        meter.charge(cursor - at)?;
        Ok(None)
    }

    fn match_capture(
        &self,
        meter: &mut impl Meter,
        at: usize,
        digit: u8,
    ) -> Result<Option<usize>, Error> {
        let index = usize::from(digit.wrapping_sub(b'1'));

        if index >= self.level || self.lengths[index] == UNFINISHED {
            return Err(Error::message(format!(
                "invalid capture index %{}",
                digit as char
            )));
        }

        let Ok(length) = usize::try_from(self.lengths[index]) else {
            return Ok(None);
        };

        meter.charge_bytes(length)?;
        let captured = &self.source[self.starts[index]..self.starts[index] + length];

        if self.source.len() - at >= length && &self.source[at..at + length] == captured {
            Ok(Some(at + length))
        } else {
            Ok(None)
        }
    }
}

const CLASSES: &[u8; 11] = b"acdglpsuwxz";

const fn is_in_class(byte: u8, class: u8) -> bool {
    match class {
        b'a' => byte.is_ascii_alphabetic(),
        b'c' => byte.is_ascii_control(),
        b'd' => byte.is_ascii_digit(),
        b'g' => byte.is_ascii_graphic(),
        b'l' => byte.is_ascii_lowercase(),
        b'p' => byte.is_ascii_punctuation(),
        b's' => matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c),
        b'u' => byte.is_ascii_uppercase(),
        b'w' => byte.is_ascii_alphanumeric(),
        b'x' => byte.is_ascii_hexdigit(),
        _ => byte == 0,
    }
}

/// Which classes each byte belongs to, one bit per entry of `CLASSES`.
static MEMBERSHIP: [u16; 256] = {
    let mut table = [0; 256];
    let mut byte = 0;

    while byte < table.len() {
        let mut class = 0;

        while class < CLASSES.len() {
            if is_in_class(byte as u8, CLASSES[class]) {
                table[byte] |= 1 << class;
            }

            class += 1;
        }

        byte += 1;
    }

    table
};

/// The bit of each class letter, in either case; zero for every other byte.
static CLASS_BIT: [u16; 256] = {
    let mut table = [0; 256];
    let mut class = 0;

    while class < CLASSES.len() {
        table[CLASSES[class] as usize] = 1 << class;
        table[CLASSES[class].to_ascii_uppercase() as usize] = 1 << class;
        class += 1;
    }

    table
};

#[inline(always)]
/// Reads a whole pattern without matching anything, and gives the error that a match would raise.
pub fn check(pattern: &[u8]) -> Result<(), String> {
    let pattern = pattern.strip_prefix(b"^").unwrap_or(pattern);

    Matcher::new(b"", pattern)
        .check()
        .map_err(|error| crate::vm::display(&error.value()))
}

fn class_matches(byte: u8, class: u8) -> bool {
    let bit = CLASS_BIT[usize::from(class)];

    if bit == 0 {
        return class == byte;
    }

    (MEMBERSHIP[usize::from(byte)] & bit != 0) != class.is_ascii_uppercase()
}

pub fn has_specials(pattern: &[u8]) -> bool {
    pattern.iter().any(|byte| b"^$*+?.([%-".contains(byte))
}

fn occurs(source: &[u8], pattern: &[u8], meter: &mut impl Meter) -> Result<bool, Error> {
    let body = pattern.strip_prefix(b"^");
    let mut matcher = Matcher::new(source, body.unwrap_or(pattern));

    if body.is_some() {
        return Ok(matcher.do_match(meter, 0, 0)?.is_some());
    }

    let mut from = 0;

    while let Some(at) = matcher.candidate(meter, from)? {
        matcher.reset();

        if matcher.do_match(meter, at, 0)?.is_some() {
            return Ok(true);
        }

        from = at + 1;
    }

    Ok(false)
}

/// Whether a Lua pattern occurs in `source`; one that is malformed or takes too long matches nothing.
pub fn is_match(source: &[u8], pattern: &[u8]) -> bool {
    occurs(source, pattern, &mut StepLimit(MAX_UNMETERED_STEPS)).unwrap_or(false)
}
