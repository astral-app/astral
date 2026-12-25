mod layout;
mod pieces;
mod spacing;
mod wrapping;

use crate::keywords::fix;
use pieces::same_code;

pub use layout::{indent_after, indent_of};

const LINE_WIDTH: usize = 100;
const TAB_WIDTH: usize = 4;

/// Spaces, wraps and indents the code. Unfinished code is only indented.
pub fn format(source: &str) -> String {
    format_to(source, LINE_WIDTH)
}

/// The same for lines of another width.
pub fn format_to(source: &str, most: usize) -> String {
    let renamed = fix(&source.replace("\r\n", "\n"));

    if !crate::syntax::concrete::errors(&renamed).is_empty() {
        return layout::layout(&renamed, true);
    }

    let formatted = wrapping::wrapped(layout::layout(&spacing::spaced(&renamed), false), most);

    if same_code(&renamed, &formatted) {
        formatted
    } else {
        layout::layout(&renamed, true)
    }
}

/// Indents the code and leaves the rest of each line as it is.
pub fn indented(source: &str) -> String {
    layout::layout(&fix(&source.replace("\r\n", "\n")), true)
}

pub fn format_plain_lua(source: &str) -> String {
    layout::layout(&source.replace("\r\n", "\n"), true)
}
