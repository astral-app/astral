/// The character an entity such as `lt` or `#34` stands for.
pub fn entity(name: &[u8]) -> Option<char> {
    match name {
        b"amp" => return Some('&'),
        b"lt" => return Some('<'),
        b"gt" => return Some('>'),
        b"quot" => return Some('"'),
        b"apos" => return Some('\''),
        _ => {}
    }

    let digits = std::str::from_utf8(name.strip_prefix(b"#")?).ok()?;

    let code = match digits.strip_prefix(['x', 'X']) {
        Some(digits) => u32::from_str_radix(digits, 16),
        None => digits.parse(),
    };

    char::from_u32(code.ok()?)
}
