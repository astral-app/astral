const SHORT_HAYSTACK: usize = 512;

pub fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    match needle {
        [] => Some(0),
        [byte] => memchr::memchr(*byte, haystack),
        [first, rest @ ..] if haystack.len() <= SHORT_HAYSTACK => {
            memchr::memchr_iter(*first, haystack)
                .find(|&index| haystack[index + 1..].starts_with(rest))
        }
        _ => memchr::memmem::find(haystack, needle),
    }
}

pub fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    find(haystack, needle).is_some()
}

pub fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        let digits = bytes
            .get(index + 1..index + 3)
            .and_then(|pair| core::str::from_utf8(pair).ok());

        if bytes[index] == b'%'
            && let Some(byte) = digits.and_then(|pair| u8::from_str_radix(pair, 16).ok())
        {
            decoded.push(byte);
            index += 3;
            continue;
        }

        decoded.push(if bytes[index] == b'+' {
            b' '
        } else {
            bytes[index]
        });
        index += 1;
    }

    String::from_utf8_lossy(&decoded).into_owned()
}
