use crate::fixes::release;

const KEPT_VERSIONS: usize = 20;

/// Adds the version of a report to the newest ones kept, and tells whether it is news.
pub fn note(versions: &mut Vec<String>, version: &str) -> bool {
    if version.is_empty() || versions.iter().any(|known| known == version) {
        return false;
    }

    if versions.len() >= KEPT_VERSIONS
        && let Some(oldest) = (0..versions.len()).min_by_key(|index| release(&versions[*index]))
    {
        if release(version) <= release(&versions[oldest]) {
            return false;
        }

        versions.remove(oldest);
    }

    versions.push(version.to_owned());

    true
}

#[cfg(test)]
mod tests {
    use super::{KEPT_VERSIONS, note};

    #[test]
    fn a_long_lived_crash_names_each_version_once() {
        let mut versions = Vec::new();
        let rising = (1..=25).map(|minor| format!("0.{minor}.0"));
        let news = rising
            .filter(|version| note(&mut versions, version))
            .count();

        assert_eq!(news, 25);
        assert_eq!(versions.len(), KEPT_VERSIONS);
        assert_eq!(versions.last().map(String::as_str), Some("0.25.0"));
        assert_eq!(versions.first().map(String::as_str), Some("0.6.0"));

        for repeated in ["0.25.0", "0.25.0", "0.25.0", "0.1.0"] {
            assert!(!note(&mut versions, repeated));
        }
    }

    #[test]
    fn a_full_list_drops_its_oldest_version_wherever_it_stands() {
        let mut versions: Vec<String> = (10..30).map(|minor| format!("0.{minor}.0")).collect();
        versions.swap(0, 7);

        assert!(note(&mut versions, "0.100.0"));
        assert!(!versions.contains(&"0.10.0".to_owned()));
        assert!(!note(&mut versions, "next"));
        assert!(!note(&mut versions, ""));
    }
}
