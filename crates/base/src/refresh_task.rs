use std::path::Path;

pub const IDENTIFIER: &str = "com.hammerandchisel.discord.astral-refresh";
pub const CONTINUED_IDENTIFIER: &str = "com.hammerandchisel.discord.astral-work.*";
const SUFFIX: &str = ".astral-refresh";
pub const WAKE_URL: &str = "https://astral.llc/catalog/index.toml.sig";
const WAKE_SUFFIX: &str = ".astral-wake";
const CONTINUED_SUFFIX: &str = ".astral-work.*";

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

/// The background download session that wakes the app when its signer renamed the app but not the refresh
/// task, so iOS would never run that task.
pub fn wake_session(task: &RefreshTask, bundle_id: &str, live_container: bool) -> Option<String> {
    (*task == RefreshTask::Unreachable && !live_container && !bundle_id.is_empty())
        .then(|| format!("{bundle_id}{WAKE_SUFFIX}"))
}

pub fn continued(permitted: &[String], bundle_id: &str, request: u64) -> Option<String> {
    permitted
        .iter()
        .find(|identifier| {
            identifier.ends_with(CONTINUED_SUFFIX) && is_under(identifier, bundle_id)
        })
        .map(|identifier| format!("{}{request}", identifier.trim_end_matches('*')))
}

pub fn app_folder(bundle: &Path) -> &Path {
    bundle
        .ancestors()
        .find(|folder| {
            folder
                .extension()
                .is_some_and(|extension| extension == "app")
        })
        .unwrap_or(bundle)
}

pub fn renamed(identifier: &str, original_app_id: &str, bundle_id: &str) -> Option<String> {
    is_under(identifier, original_app_id)
        .then(|| format!("{bundle_id}{}", &identifier[original_app_id.len()..]))
}
