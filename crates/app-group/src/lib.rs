pub mod private_folder;
#[cfg(target_os = "ios")]
mod remap;

#[cfg(target_os = "ios")]
pub use remap::{Fallback, install};

pub const DISCORD_APP_GROUP: &str = "group.com.hammerandchisel.discord";

/// The group Discord's shared data goes to. When no name tells, the app marks the one it takes, and its
/// extensions look for that mark, because a signer may list the groups in another order for each of them.
pub fn choose<'a>(
    groups: &'a [String],
    bundle_id: &str,
    is_marked: impl Fn(&str) -> bool,
) -> Option<&'a str> {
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
        .or_else(|| groups.iter().find(|group| is_marked(group)))
        .or_else(|| groups.iter().find(|group| !group.is_empty()))
        .map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groups(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn a_name_decides_before_a_mark() {
        let signed = groups(&["group.other", "group.com.hammerandchisel.discord.ABC"]);
        assert_eq!(
            choose(&signed, "x", |group| group == "group.other"),
            Some("group.com.hammerandchisel.discord.ABC")
        );
    }

    #[test]
    fn the_app_and_its_extensions_agree_in_any_order() {
        let marked = |group: &str| group == "group.b";
        assert_eq!(
            choose(&groups(&["group.a", "group.b"]), "x", marked),
            choose(&groups(&["group.b", "group.a"]), "x", marked)
        );
        assert_eq!(
            choose(&groups(&["group.a", "group.b"]), "x", |_| false),
            Some("group.a")
        );
        assert_eq!(choose(&[], "x", |_| true), None);
    }
}
