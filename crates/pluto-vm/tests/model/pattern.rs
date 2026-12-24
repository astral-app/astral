const SPECIAL: &[u8] = b"^$*+?.([%-";

pub struct Malformed;

type Found<T> = Result<T, Malformed>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Length {
    Open,
    Position,
    Closed(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Captured {
    Text(Vec<u8>),
    Position(usize),
}

/// Lua's pattern matching written as plainly as its manual, to compare the fast one with.
pub struct Matcher<'t> {
    text: &'t [u8],
    pattern: &'t [u8],
    captures: Vec<(usize, Length)>,
}

fn is_in_class(byte: u8, class: u8) -> bool {
    let found = match class.to_ascii_lowercase() {
        b'a' => byte.is_ascii_alphabetic(),
        b'c' => byte.is_ascii_control(),
        b'd' => byte.is_ascii_digit(),
        b'g' => byte.is_ascii_graphic(),
        b'l' => byte.is_ascii_lowercase(),
        b'p' => byte.is_ascii_punctuation(),
        b's' => byte.is_ascii_whitespace() || byte == 11,
        b'u' => byte.is_ascii_uppercase(),
        b'w' => byte.is_ascii_alphanumeric(),
        b'x' => byte.is_ascii_hexdigit(),
        _ => return class == byte,
    };

    found != class.is_ascii_uppercase()
}

impl<'t> Matcher<'t> {
    pub fn new(text: &'t [u8], pattern: &'t [u8]) -> Self {
        Self {
            text,
            pattern,
            captures: Vec::new(),
        }
    }

    /// Where a match that starts at `start` ends.
    pub fn at(&mut self, start: usize) -> Found<Option<usize>> {
        self.captures.clear();
        self.matches(start, 0)
    }

    fn symbol(&self, at: usize) -> u8 {
        self.pattern.get(at).copied().unwrap_or(0)
    }

    fn matches(&mut self, at: usize, from: usize) -> Found<Option<usize>> {
        if from == self.pattern.len() {
            return Ok(Some(at));
        }

        match (self.symbol(from), self.symbol(from + 1)) {
            (b'(', b')') => return self.opened(at, from + 2, Length::Position),
            (b'(', _) => return self.opened(at, from + 1, Length::Open),
            (b')', _) => return self.closed(at, from + 1),
            (b'$', _) if from + 1 == self.pattern.len() => {
                return Ok((at == self.text.len()).then_some(at));
            }
            (b'%', b'b') => return self.balanced(at, from + 2),
            (b'%', b'f') => return self.frontier(at, from + 2),
            (b'%', digit @ b'0'..=b'9') => return self.repeated(at, from + 2, digit),
            _ => {}
        }

        let end = self.item_end(from)?;
        let fits = self.fits(at, from, end);

        match self.symbol(end) {
            b'?' => {
                if fits && let Some(found) = self.matches(at + 1, end + 1)? {
                    return Ok(Some(found));
                }

                self.matches(at, end + 1)
            }
            b'+' if fits => self.longest(at + 1, from, end),
            b'*' => self.longest(at, from, end),
            b'-' => self.shortest(at, from, end),
            _ if fits => self.matches(at + 1, end),
            _ => Ok(None),
        }
    }

    fn longest(&mut self, at: usize, from: usize, end: usize) -> Found<Option<usize>> {
        let mut count = 0;

        while self.fits(at + count, from, end) {
            count += 1;
        }

        for taken in (0..=count).rev() {
            if let Some(found) = self.matches(at + taken, end + 1)? {
                return Ok(Some(found));
            }
        }

        Ok(None)
    }

    fn shortest(&mut self, mut at: usize, from: usize, end: usize) -> Found<Option<usize>> {
        loop {
            if let Some(found) = self.matches(at, end + 1)? {
                return Ok(Some(found));
            }

            if !self.fits(at, from, end) {
                return Ok(None);
            }

            at += 1;
        }
    }

    fn opened(&mut self, at: usize, next: usize, length: Length) -> Found<Option<usize>> {
        self.captures.push((at, length));
        let found = self.matches(at, next)?;

        if found.is_none() {
            self.captures.pop();
        }

        Ok(found)
    }

    fn closed(&mut self, at: usize, next: usize) -> Found<Option<usize>> {
        let index = self
            .captures
            .iter()
            .rposition(|(_, length)| *length == Length::Open)
            .ok_or(Malformed)?;
        self.captures[index].1 = Length::Closed(at - self.captures[index].0);
        let found = self.matches(at, next)?;

        if found.is_none() {
            self.captures[index].1 = Length::Open;
        }

        Ok(found)
    }

    fn balanced(&mut self, at: usize, next: usize) -> Found<Option<usize>> {
        if next + 1 >= self.pattern.len() {
            return Err(Malformed);
        }

        let (open, close) = (self.symbol(next), self.symbol(next + 1));

        if self.text.get(at) != Some(&open) {
            return Ok(None);
        }

        let mut depth = 1;

        for index in at + 1..self.text.len() {
            let byte = self.text[index];

            if byte == close {
                depth -= 1;

                if depth == 0 {
                    return self.matches(index + 1, next + 2);
                }
            } else if byte == open {
                depth += 1;
            }
        }

        Ok(None)
    }

    fn frontier(&mut self, at: usize, next: usize) -> Found<Option<usize>> {
        if self.symbol(next) != b'[' {
            return Err(Malformed);
        }

        let end = self.item_end(next)?;
        let before = at.checked_sub(1).map_or(0, |before| self.text[before]);
        let after = self.text.get(at).copied().unwrap_or(0);

        if !self.is_in_set(before, next, end - 1) && self.is_in_set(after, next, end - 1) {
            return self.matches(at, end);
        }

        Ok(None)
    }

    fn repeated(&mut self, at: usize, next: usize, digit: u8) -> Found<Option<usize>> {
        let index = usize::from(digit).checked_sub(49).ok_or(Malformed)?;

        match self.captures.get(index) {
            None | Some((_, Length::Open)) => Err(Malformed),
            Some((_, Length::Position)) => Ok(None),
            Some((start, Length::Closed(length))) => {
                let part = &self.text[*start..start + length];

                if self.text[at..].starts_with(part) {
                    let end = at + length;
                    return self.matches(end, next);
                }

                Ok(None)
            }
        }
    }

    fn item_end(&self, from: usize) -> Found<usize> {
        let mut at = from + 1;

        match self.symbol(from) {
            b'%' if at == self.pattern.len() => Err(Malformed),
            b'%' => Ok(at + 1),
            b'[' => {
                if self.symbol(at) == b'^' {
                    at += 1;
                }

                loop {
                    if at >= self.pattern.len() {
                        return Err(Malformed);
                    }

                    at += 1;

                    if self.symbol(at - 1) == b'%' && at < self.pattern.len() {
                        at += 1;
                    }

                    if self.symbol(at) == b']' {
                        return Ok(at + 1);
                    }
                }
            }
            _ => Ok(at),
        }
    }

    fn fits(&self, at: usize, from: usize, end: usize) -> bool {
        let Some(&byte) = self.text.get(at) else {
            return false;
        };

        match self.symbol(from) {
            b'.' => true,
            b'%' => is_in_class(byte, self.symbol(from + 1)),
            b'[' => self.is_in_set(byte, from, end - 1),
            symbol => symbol == byte,
        }
    }

    fn is_in_set(&self, byte: u8, from: usize, last: usize) -> bool {
        let is_negated = self.symbol(from + 1) == b'^';
        let mut at = from + 1 + usize::from(is_negated);

        while at < last {
            let is_range = self.symbol(at + 1) == b'-' && at + 2 < last;

            let (found, length) = match self.symbol(at) {
                b'%' => (is_in_class(byte, self.symbol(at + 1)), 2),
                low if is_range => ((low..=self.symbol(at + 2)).contains(&byte), 3),
                symbol => (symbol == byte, 1),
            };

            if found {
                return !is_negated;
            }

            at += length;
        }

        is_negated
    }

    fn capture(&self, index: usize) -> Found<Captured> {
        match self.captures[index] {
            (_, Length::Open) => Err(Malformed),
            (start, Length::Position) => Ok(Captured::Position(start + 1)),
            (start, Length::Closed(length)) => {
                Ok(Captured::Text(self.text[start..start + length].to_vec()))
            }
        }
    }

    pub fn own_captures(&self) -> Found<Vec<Captured>> {
        (0..self.captures.len())
            .map(|index| self.capture(index))
            .collect()
    }

    /// The captures, or the whole match when the pattern has none.
    pub fn captures(&self, start: usize, end: usize) -> Found<Vec<Captured>> {
        if self.captures.is_empty() {
            return Ok(vec![Captured::Text(self.text[start..end].to_vec())]);
        }

        self.own_captures()
    }
}

pub fn find(text: &[u8], pattern: &[u8], from: usize) -> Found<Option<Vec<Captured>>> {
    let (is_anchored, body) = anchored(pattern);
    let mut matcher = Matcher::new(text, body);

    for start in from..=text.len() {
        if let Some(end) = matcher.at(start)? {
            let mut found = vec![Captured::Position(start + 1), Captured::Position(end)];
            found.extend(matcher.own_captures()?);
            return Ok(Some(found));
        }

        if is_anchored {
            break;
        }
    }

    Ok(None)
}

/// `string.find` looks for a pattern without special characters as it is, and so never refuses it.
pub fn find_text(text: &[u8], pattern: &[u8], from: usize) -> Found<Option<Vec<Captured>>> {
    if pattern.iter().any(|byte| SPECIAL.contains(byte)) {
        return find(text, pattern, from);
    }

    let start = (from..=text.len()).find(|start| text[*start..].starts_with(pattern));

    Ok(start.map(|start| {
        vec![
            Captured::Position(start + 1),
            Captured::Position(start + pattern.len()),
        ]
    }))
}

fn anchored(pattern: &[u8]) -> (bool, &[u8]) {
    match pattern.strip_prefix(b"^") {
        Some(rest) => (true, rest),
        None => (false, pattern),
    }
}

pub fn every(text: &[u8], pattern: &[u8]) -> Found<Vec<Vec<Captured>>> {
    let mut matcher = Matcher::new(text, pattern);
    let mut found = Vec::new();
    let mut last = None;
    let mut start = 0;

    while start <= text.len() {
        match matcher.at(start)? {
            Some(end) if last != Some(end) => {
                found.push(matcher.captures(start, end)?);
                start = end;
                last = Some(end);
            }
            _ => start += 1,
        }
    }

    Ok(found)
}

fn written(captured: &Captured) -> Vec<u8> {
    match captured {
        Captured::Text(text) => text.clone(),
        Captured::Position(position) => position.to_string().into_bytes(),
    }
}

fn filled(template: &[u8], whole: &[u8], captures: &[Captured]) -> Found<Vec<u8>> {
    let mut out = Vec::new();
    let mut bytes = template.iter();

    while let Some(&byte) = bytes.next() {
        if byte != b'%' {
            out.push(byte);
            continue;
        }

        match bytes.next() {
            Some(b'%') => out.push(b'%'),
            Some(b'0') => out.extend_from_slice(whole),
            Some(digit @ b'1'..=b'9') => {
                let captured = captures.get(usize::from(digit - b'1')).ok_or(Malformed)?;
                out.extend(written(captured));
            }
            _ => return Err(Malformed),
        }
    }

    Ok(out)
}

pub fn replace(
    text: &[u8],
    pattern: &[u8],
    template: &[u8],
    most: usize,
) -> Found<(Vec<u8>, usize)> {
    let (is_anchored, body) = anchored(pattern);
    let mut matcher = Matcher::new(text, body);
    let mut out = Vec::new();
    let mut count = 0;
    let mut last = None;
    let mut start = 0;

    while count < most {
        match matcher.at(start)? {
            Some(end) if last != Some(end) => {
                count += 1;
                let captures = matcher.captures(start, end)?;
                out.extend(filled(template, &text[start..end], &captures)?);
                start = end;
                last = Some(end);
            }
            _ if start < text.len() => {
                out.push(text[start]);
                start += 1;
            }
            _ => break,
        }

        if is_anchored {
            break;
        }
    }

    out.extend_from_slice(&text[start..]);
    Ok((out, count))
}
