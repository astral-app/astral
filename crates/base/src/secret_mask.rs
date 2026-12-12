use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::LazyLock;

use arc_swap::ArcSwap;

const MIN_MASKED: usize = 4;
const MASK: &str = "[secret]";

static SECRETS: LazyLock<ArcSwap<BTreeSet<String>>> = LazyLock::new(ArcSwap::default);

pub fn remember(value: &str) {
    if value.len() >= MIN_MASKED && !SECRETS.load().contains(value) {
        SECRETS.rcu(|secrets| {
            let mut secrets = BTreeSet::clone(secrets);
            secrets.insert(value.to_owned());
            secrets
        });
    }
}

pub fn forget(value: &str) {
    if SECRETS.load().contains(value) {
        SECRETS.rcu(|secrets| {
            let mut secrets = BTreeSet::clone(secrets);
            secrets.remove(value);
            secrets
        });
    }
}

pub fn mask(text: &str) -> Cow<'_, str> {
    let secrets = SECRETS.load();
    let found: Vec<&String> = secrets
        .iter()
        .filter(|secret| text.contains(secret.as_str()))
        .collect();

    if found.is_empty() {
        return Cow::Borrowed(text);
    }

    let mut longest_first = found;
    longest_first.sort_by_key(|secret| core::cmp::Reverse(secret.len()));
    let mut masked = text.to_owned();

    for secret in longest_first {
        masked = masked.replace(secret.as_str(), MASK);
    }

    Cow::Owned(masked)
}

pub fn mask_bytes(text: &[u8]) -> Cow<'_, [u8]> {
    if SECRETS.load().is_empty() {
        return Cow::Borrowed(text);
    }

    match core::str::from_utf8(text) {
        Ok(text) => match mask(text) {
            Cow::Borrowed(text) => Cow::Borrowed(text.as_bytes()),
            Cow::Owned(masked) => Cow::Owned(masked.into_bytes()),
        },
        Err(_) => Cow::Borrowed(text),
    }
}
