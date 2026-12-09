use std::sync::LazyLock;

use memchr::memmem::Finder;

const MIN_SNOWFLAKE_DIGITS: usize = 15;

static AVATAR_MARKERS: LazyLock<[Finder<'static>; 2]> =
    LazyLock::new(|| [Finder::new(b"/avatars/"), Finder::new(b"/users/")]);

pub fn parse_id(text: &[u8]) -> u64 {
    let digits = text.iter().take_while(|byte| byte.is_ascii_digit()).count();

    if digits < MIN_SNOWFLAKE_DIGITS {
        return 0;
    }

    text[..digits].iter().fold(0u64, |value, digit| {
        value.wrapping_mul(10).wrapping_add(u64::from(digit - b'0'))
    })
}

pub fn avatar_user(text: &[u8]) -> u64 {
    AVATAR_MARKERS
        .iter()
        .flat_map(|marker| {
            marker
                .find_iter(text)
                .map(move |index| parse_id(&text[index + marker.needle().len()..]))
        })
        .find(|user| *user != 0)
        .unwrap_or(0)
}

pub fn prefixed(text: &[u8], prefix: &[u8]) -> Option<u64> {
    if text.len() <= prefix.len() || !text.starts_with(prefix) {
        return None;
    }

    let id = parse_id(&text[prefix.len()..]);

    (id != 0).then_some(id)
}
