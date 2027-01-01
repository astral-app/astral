use crate::fixes::release;

pub const KEPT_VERSIONS: usize = 20;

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
