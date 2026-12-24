use std::sync::OnceLock;

use regex_lite::Regex;

const LIMIT: usize = 6000;

struct Patterns {
    token: Regex,
    mfa: Regex,
    secret: Regex,
    private_content: Regex,
    private_path: Regex,
    query: Regex,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();

    PATTERNS.get_or_init(|| Patterns {
        token: Regex::new(r"[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{4,}\.[A-Za-z0-9_-]{20,}").expect("token pattern"),
        mfa: Regex::new(r"(?i)mfa\.[A-Za-z0-9_-]{20,}").expect("mfa pattern"),
        secret: Regex::new(
            r"(?i)((?:authorization|access_token|refresh_token|handoff_token|handoff_key|token|password|secret|session)\s*[:=]\s*)(?:bearer\s+)?[^\s,;]+",
        )
        .expect("secret pattern"),
        private_content: Regex::new(r"(?i)((?:message|content|body|cookie|set-cookie)\s*[:=]\s*)[^\r\n]*").expect("content pattern"),
        private_path: Regex::new(r"(?:file://)?(?:/Users/|/home/|/var/mobile/|/private/var/|/data/user/[0-9]+/|/storage/emulated/[0-9]+/)[^\s]+")
            .expect("path pattern"),
        query: Regex::new(r"(?i)(https?://[^\s?#]+)\?[^\s#]*").expect("query pattern"),
    })
}

const ID_LENGTHS: core::ops::RangeInclusive<usize> = 17..=20;
const ID_PLACEHOLDER: &str = "[id]";

fn is_fraction_or_hex(before: &str) -> bool {
    let decimal = before
        .strip_suffix('.')
        .is_some_and(|whole| whole.ends_with(|character: char| character.is_ascii_digit()));

    decimal || before.ends_with("0x")
}

/// Replaces the numbers that are long enough to be Discord IDs.
pub fn mask_ids(text: &str) -> String {
    let mut masked = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(start) = rest.find(|character: char| character.is_ascii_digit()) {
        let digits = rest[start..].bytes().take_while(u8::is_ascii_digit).count();
        let (before, number) = (&rest[..start], &rest[start..start + digits]);
        masked.push_str(before);

        if ID_LENGTHS.contains(&digits) && !is_fraction_or_hex(&masked) {
            masked.push_str(ID_PLACEHOLDER);
        } else {
            masked.push_str(number);
        }

        rest = &rest[start + digits..];
    }

    masked.push_str(rest);
    masked
}

fn truncated(text: &str, limit: usize) -> &str {
    let mut end = text.len().min(limit);

    while !text.is_char_boundary(end) {
        end -= 1;
    }

    &text[..end]
}

pub fn sanitize(text: &[u8]) -> String {
    let lossy = String::from_utf8_lossy(text);
    let masked = astral_base::secret_mask::mask(&lossy);
    let patterns = patterns();
    let mut sanitized = patterns
        .token
        .replace_all(truncated(&masked, LIMIT), "[redacted]")
        .into_owned();
    sanitized = patterns
        .mfa
        .replace_all(&sanitized, "[redacted]")
        .into_owned();
    sanitized = patterns
        .secret
        .replace_all(&sanitized, "${1}[redacted]")
        .into_owned();
    sanitized = patterns
        .private_content
        .replace_all(&sanitized, "${1}[redacted]")
        .into_owned();
    sanitized = patterns
        .private_path
        .replace_all(&sanitized, "[private path]")
        .into_owned();
    sanitized = patterns
        .query
        .replace_all(&sanitized, "${1}?[redacted]")
        .into_owned();

    truncated(&sanitized, LIMIT).to_owned()
}
