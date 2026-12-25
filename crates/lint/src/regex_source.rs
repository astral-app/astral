/// The pattern and the flags of `/pattern/flags`. A bare pattern has no flags.
pub fn split(source: &str) -> (&str, &str) {
    source
        .strip_prefix('/')
        .and_then(|rest| rest.rsplit_once('/'))
        .filter(|(body, flags)| {
            !body.is_empty() && flags.chars().all(|flag| flag.is_ascii_alphabetic())
        })
        .unwrap_or((source, ""))
}
