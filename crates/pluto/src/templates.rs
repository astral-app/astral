const FLAGS: &[u8] = b"-+#0";
const CONVERSIONS: &[u8] = b"cdiuxXoaAeEfFgGs";
const QUOTED: &[u8] = b"q";
const MOST_DIGITS: usize = 2;

/// What a symbol in the braces of a text template means there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symbol {
    /// It belongs to the value.
    Code,
    /// The `}` that ends the value.
    End,
    /// The `:` before a number format such as `.2f`, which takes `length` bytes.
    Format { length: usize, is_known: bool },
}

/// Reads the code in the braces of a text template symbol by symbol, to find where it ends and
/// whether it has a number format.
#[derive(Debug, Clone, Copy, Default)]
pub struct Braces {
    open: usize,
    brackets: usize,
    choices: usize,
}

fn digits(text: &[u8]) -> usize {
    text.iter()
        .take(MOST_DIGITS)
        .take_while(|byte| byte.is_ascii_digit())
        .count()
}

fn is_known(format: &[u8]) -> bool {
    let flags = format
        .iter()
        .take_while(|byte| FLAGS.contains(byte))
        .count();
    let rest = &format[flags..];
    let rest = &rest[digits(rest)..];

    let rest = match rest {
        [b'.', precision @ ..] => &precision[digits(precision)..],
        _ => rest,
    };

    format == QUOTED || matches!(rest, [conversion] if CONVERSIONS.contains(conversion))
}

fn is_name(text: &[u8]) -> bool {
    text.first().is_some_and(|byte| !byte.is_ascii_digit())
        && text
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_' || *byte >= 0x80)
}

fn format_in(after: &[u8]) -> Option<Symbol> {
    let length = after
        .iter()
        .position(|byte| b"}{([\"'\r\n".contains(byte))
        .filter(|end| after[*end] == b'}')?;
    let format = &after[..length];
    let is_known = is_known(format);
    let names_a_method = format.trim_ascii().len() > 1 && is_name(format.trim_ascii());

    (is_known || !names_a_method).then_some(Symbol::Format { length, is_known })
}

fn starts_choice(after: &[u8]) -> bool {
    !matches!(after.trim_ascii_start(), [b'[' | b':', ..])
        && !matches!(after.trim_ascii_start(), [b'.', next, ..] if !next.is_ascii_digit())
}

impl Braces {
    /// Reads `symbol`, a token of one character, with the source `after` it.
    pub fn read(&mut self, symbol: u8, after: &[u8]) -> Symbol {
        let is_outside = self.open == 0 && self.brackets == 0;

        match symbol {
            b'{' => self.open += 1,
            b'}' if self.open == 0 => return Symbol::End,
            b'}' => self.open -= 1,
            b'(' | b'[' => self.brackets += 1,
            b')' | b']' => self.brackets = self.brackets.saturating_sub(1),
            b'?' if is_outside && starts_choice(after) => self.choices += 1,
            b':' if is_outside && self.choices > 0 => self.choices -= 1,
            b':' if is_outside => return format_in(after).unwrap_or(Symbol::Code),
            _ => {}
        }

        Symbol::Code
    }
}

#[cfg(test)]
mod tests {
    use super::{Braces, Symbol};

    fn read(source: &str) -> (usize, Option<&str>, bool) {
        let mut braces = Braces::default();

        for (index, symbol) in source.bytes().enumerate() {
            match braces.read(symbol, &source.as_bytes()[index + 1..]) {
                Symbol::Code => {}
                Symbol::End => return (index, None, true),
                Symbol::Format { length, is_known } => {
                    let end = index + 1 + length;
                    return (end, Some(&source[index + 1..end]), is_known);
                }
            }
        }

        panic!("{source} has no end")
    }

    #[test]
    fn a_format_is_read_after_the_whole_value() {
        for (source, format) in [
            ("x:.2f}", ".2f"),
            ("a + b:02d}", "02d"),
            ("t:size():d}", "d"),
            ("{ a = 1 }[k]:-8s}", "-8s"),
            ("on ? 1 : 2:+d}", "+d"),
            ("t?.n:#x}", "#x"),
        ] {
            assert_eq!(read(source).1, Some(format), "{source}");
            assert!(read(source).2, "{source}");
        }
    }

    #[test]
    fn other_colons_belong_to_the_value() {
        for source in [
            "x:lower()}",
            "on ? a:d}",
            "on ? .5:d}",
            "f(x ? a:d)}",
            "x |> text:upper}",
            "x:rep{ 2 }}",
        ] {
            assert_eq!(read(source), (source.len() - 1, None, true), "{source}");
        }
    }

    #[test]
    fn a_format_that_does_not_exist_is_told_apart() {
        for source in [
            "x:2}", "x:.2z}", "x: .2f}", "x:}", "x:123d}", "x:>8}", "x:y}",
        ] {
            assert!(!read(source).2, "{source}");
        }
    }
}
