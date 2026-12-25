use crate::syntax::concrete::{TokenKind, parse};

use super::pieces::{Piece, pieces};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Gap {
    Nothing,
    Space,
    /// One space if there is any, nothing otherwise.
    Shortened,
    Kept,
}

const LEFT_ALONE: [&str; 3] = ["attribute", "preprocessor_statement", "ERROR"];
const JOINING: [&str; 3] = [".", "?.", "::"];

const OPERATIONS: [&str; 6] = [
    "binary_expression",
    "assignment_statement",
    "compound_assignment_statement",
    "pipe_expression",
    "membership_expression",
    "ternary_expression",
];

const BETWEEN_SPACES: [&str; 4] = ["=", "->", "=>", ":="];
const ENDINGS: [&str; 4] = [",", ";", ")", "}"];

fn is_word(piece: &Piece) -> bool {
    piece.kind == TokenKind::Keyword
}

fn is_symbol(piece: &Piece) -> bool {
    piece.kind == TokenKind::Symbol
}

fn is_operator(piece: &Piece) -> bool {
    is_symbol(piece)
        && !piece.copies
        && (BETWEEN_SPACES.contains(&piece.text) || OPERATIONS.contains(&piece.owner))
}

fn inside_bracket(left: &Piece, right: &Piece) -> Option<Gap> {
    let opens = is_symbol(left);
    let closes = is_symbol(right);

    match (left.text, right.text) {
        ("{", "}") if opens && closes => Some(Gap::Nothing),
        ("{", _) if opens => Some(Gap::Space),
        (_, "}") if closes => Some(Gap::Space),
        ("[", text) if opens && text.starts_with('[') => Some(Gap::Kept),
        (text, "]") if closes && text.ends_with(']') => Some(Gap::Kept),
        ("(" | "[", _) if opens => Some(Gap::Nothing),
        (_, ")" | "]") if closes => Some(Gap::Nothing),
        _ => None,
    }
}

fn around_colon(left: &Piece, right: &Piece) -> Option<Gap> {
    let colon = [left, right]
        .into_iter()
        .find(|piece| is_symbol(piece) && [":", "?:"].contains(&piece.text))?;

    Some(match (colon.owner, colon.text) {
        ("method_index_expression", _) => Gap::Nothing,
        ("ternary_expression", _) => Gap::Space,
        (_, "?:") => Gap::Kept,
        _ if std::ptr::eq(colon, left) => Gap::Space,
        _ => Gap::Nothing,
    })
}

fn after_prefix(left: &Piece, right: &Piece) -> Option<Gap> {
    if left.copies {
        return Some(Gap::Nothing);
    }

    if left.owner != "unary_expression" {
        return None;
    }

    Some(if left.text == "not" {
        Gap::Space
    } else if right.text.starts_with(left.text) {
        Gap::Kept
    } else {
        Gap::Nothing
    })
}

fn before_bracket(right: &Piece) -> Option<Gap> {
    let attached = match right.text {
        "(" => ["arguments", "parameters"].contains(&right.owner),
        "[" => right.owner == "bracket_index_expression",
        _ => false,
    };

    attached.then_some(Gap::Nothing)
}

fn leaves_value_out(right: &Piece, next: Option<&Piece>) -> bool {
    right.text == "=" && next.is_none_or(|next| ENDINGS.contains(&next.text))
}

fn gap(left: &Piece, right: &Piece, next: Option<&Piece>) -> Gap {
    if right.kind == TokenKind::Comment {
        return if left.end == right.start {
            Gap::Space
        } else {
            Gap::Kept
        };
    }

    if left.kind == TokenKind::Comment
        || LEFT_ALONE.contains(&left.owner)
        || LEFT_ALONE.contains(&right.owner)
        || leaves_value_out(right, next)
    {
        return Gap::Kept;
    }

    if [",", ";"].contains(&right.text) && is_symbol(right) {
        return Gap::Nothing;
    }

    if let Some(gap) = inside_bracket(left, right) {
        return gap;
    }

    if [",", ";"].contains(&left.text) && is_symbol(left) {
        return Gap::Space;
    }

    if [left, right]
        .iter()
        .any(|piece| is_symbol(piece) && JOINING.contains(&piece.text))
    {
        return Gap::Nothing;
    }

    if let Some(gap) = around_colon(left, right)
        .or_else(|| after_prefix(left, right))
        .or_else(|| before_bracket(right))
    {
        return gap;
    }

    if is_operator(left) || is_operator(right) || is_word(left) || is_word(right) {
        Gap::Space
    } else {
        Gap::Shortened
    }
}

fn separator<'a>(between: &'a str, gap: Gap) -> &'a str {
    match gap {
        Gap::Nothing => "",
        Gap::Space => " ",
        Gap::Shortened if !between.is_empty() => " ",
        Gap::Shortened | Gap::Kept => between,
    }
}

/// Puts the usual space between the tokens that share a line.
pub fn spaced(source: &str) -> String {
    let pieces = pieces(source, &parse(source));
    let mut output = String::with_capacity(source.len());
    let mut strings = 0usize;
    let mut end = 0;

    for (index, piece) in pieces.iter().enumerate() {
        let between = &source[end..piece.start];
        let before = index.checked_sub(1).map(|before| &pieces[before]);

        match before {
            Some(before) if strings == 0 && !between.contains('\n') => output.push_str(separator(
                between,
                gap(before, piece, pieces.get(index + 1)),
            )),
            _ => output.push_str(between),
        }

        output.push_str(piece.text);
        end = piece.end;

        match piece.kind {
            TokenKind::InterpolationStart => strings += 1,
            TokenKind::InterpolationEnd => strings = strings.saturating_sub(1),
            _ => {}
        }
    }

    output.push_str(&source[end..]);
    output
}
