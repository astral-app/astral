#[cfg(target_os = "ios")]
mod remap;

#[cfg(target_os = "ios")]
pub use remap::{Fallback, install};

pub const DISCORD_APP_GROUP: &str = "group.com.hammerandchisel.discord";

pub fn choose<'a>(groups: &'a [String], bundle_id: &str) -> Option<&'a str> {
    let containing = |text: &str| {
        groups
            .iter()
            .find(|group| !text.is_empty() && group.contains(text))
    };

    groups
        .iter()
        .find(|group| *group == DISCORD_APP_GROUP)
        .or_else(|| containing(DISCORD_APP_GROUP))
        .or_else(|| containing(bundle_id))
        .or_else(|| groups.iter().find(|group| !group.is_empty()))
        .map(String::as_str)
}
