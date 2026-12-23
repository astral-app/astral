pub const IDENTIFIER: &str = "com.hammerandchisel.discord.astral-refresh";
const SUFFIX: &str = ".astral-refresh";

#[derive(Debug, PartialEq, Eq)]
pub enum RefreshTask {
    Undeclared,
    Unreachable,
    Ready(String),
}

fn is_under(identifier: &str, bundle_id: &str) -> bool {
    identifier
        .strip_prefix(bundle_id)
        .is_some_and(|rest| !bundle_id.is_empty() && rest.starts_with('.'))
}

pub fn find(permitted: &[String], bundle_id: &str, live_container: bool) -> RefreshTask {
    let mut declared = permitted
        .iter()
        .filter(|identifier| identifier.ends_with(SUFFIX))
        .peekable();

    if declared.peek().is_none() {
        return RefreshTask::Undeclared;
    }

    if live_container {
        return RefreshTask::Unreachable;
    }

    declared
        .find(|identifier| is_under(identifier, bundle_id))
        .map_or(RefreshTask::Unreachable, |identifier| {
            RefreshTask::Ready(identifier.clone())
        })
}

pub fn renamed(identifier: &str, original_app_id: &str, bundle_id: &str) -> Option<String> {
    is_under(identifier, original_app_id)
        .then(|| format!("{bundle_id}{}", &identifier[original_app_id.len()..]))
}
